//! The desktop's side of the Phone remote: IPC for the main window, and the real WebView,
//! frontend build and media server behind the server's interfaces.

use std::net::{IpAddr, SocketAddr, UdpSocket};
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use futures_util::StreamExt;
use serde::Serialize;
use tauri::{AppHandle, Emitter, State};

use super::server::{self, Assets, Audio, Server, Upstream};
use super::{is_lan, DeskAudio, DeskEvent, Desktop, DeviceInfo, Hub, Snapshot};
use crate::error::{AppError, Code, Result};

/// Tried first, so a bookmark on the phone keeps working.
const PORT: u16 = 47860;
const GRACE: Duration = Duration::from_secs(15);

struct WebView(AppHandle);

impl Desktop for WebView {
    fn send(&self, event: DeskEvent) {
        if let Err(e) = self.0.emit_to("main", "remote://event", event) {
            tracing::warn!("phone remote event: {e}");
        }
    }
}

struct Bundle(AppHandle);

impl Assets for Bundle {
    fn get(&self, path: &str) -> Option<(Vec<u8>, String)> {
        let asset = self.0.asset_resolver().get(path.into())?;
        // Tauri answers unknown paths with the desktop's index.html.
        let fallback = asset.mime_type == "text/html" && !path.ends_with(".html");
        (!fallback).then_some((asset.bytes, asset.mime_type))
    }
}

pub(crate) struct Media(reqwest::Client);

impl Media {
    pub(crate) fn new() -> Result<Self> {
        // Redirects stay on the media hosts.
        let redirects = reqwest::redirect::Policy::custom(|attempt| {
            let url = attempt.url();
            if attempt.previous().len() < 5 && super::playable(url.as_str()) {
                attempt.follow()
            } else {
                attempt.stop()
            }
        });
        reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(10))
            .redirect(redirects)
            .build()
            .map(Self)
            .map_err(|e| AppError::new(Code::Internal, e.to_string()))
    }
}

#[async_trait]
impl Upstream for Media {
    async fn get(&self, url: &str, range: Option<&str>) -> Result<Audio> {
        let response = self
            .0
            .get(url)
            .header("Range", range.unwrap_or("bytes=0-"))
            .send()
            .await
            .map_err(|e| AppError::new(Code::Network, e.without_url().to_string()))?;
        let header = |name: &str| {
            response
                .headers()
                .get(name)
                .and_then(|v| v.to_str().ok())
                .map(str::to_string)
        };
        let (content_type, content_length, content_range) = (
            header("content-type"),
            header("content-length"),
            header("content-range"),
        );
        let status = response.status().as_u16();
        let body = futures_util::stream::unfold(Some(response), |response| async {
            let mut response = response?;
            match response.chunk().await {
                Ok(Some(chunk)) => Some((Ok(chunk), Some(response))),
                Ok(None) => None,
                Err(e) => Some((Err(std::io::Error::other(e.without_url())), None)),
            }
        })
        .boxed();
        Ok(Audio {
            status,
            content_type,
            content_length,
            content_range,
            body,
        })
    }
}

/// This machine's address on the network it reaches the world through. Connecting a UDP
/// socket only picks a route; nothing is sent.
pub(crate) fn lan_address() -> Result<IpAddr> {
    let find = || -> std::io::Result<IpAddr> {
        let socket = UdpSocket::bind("0.0.0.0:0")?;
        socket.connect("192.0.2.1:9")?;
        Ok(socket.local_addr()?.ip())
    };
    match find() {
        Ok(ip) if is_lan(ip) && !ip.is_loopback() => Ok(ip),
        _ => Err(AppError::new(Code::Network, "No local network found")),
    }
}

pub struct Remote {
    pub(crate) hub: Arc<Hub>,
    server: tokio::sync::Mutex<Option<Server>>,
}

impl Remote {
    pub fn new(app: &AppHandle, data_dir: &std::path::Path) -> Self {
        Self {
            hub: Hub::new(
                data_dir.join("remote.json"),
                Arc::new(WebView(app.clone())),
                GRACE,
            ),
            server: Default::default(),
        }
    }

    /// Opens the server if the user turned the remote on; does nothing otherwise.
    pub async fn start_if_enabled(&self, app: &AppHandle) -> Result<()> {
        if !self.hub.enabled() {
            return Ok(());
        }
        let mut slot = self.server.lock().await;
        // Bound to the local network's address only, never to every interface.
        let ip = lan_address()?;
        if slot.as_ref().is_some_and(|s| s.address.ip() == ip) {
            return Ok(());
        }
        // Another network since it was opened: the old address leads nowhere.
        slot.take();
        let media = Arc::new(Media::new()?);
        let open = |port| {
            server::start(
                self.hub.clone(),
                Arc::new(Bundle(app.clone())),
                media.clone(),
                SocketAddr::new(ip, port),
            )
        };
        *slot = Some(match open(PORT).await {
            Ok(server) => server,
            Err(_) => open(0).await?,
        });
        Ok(())
    }

    async fn status(&self) -> Status {
        let url = self
            .server
            .lock()
            .await
            .as_ref()
            .map(|s| format!("http://{}", s.address));
        Status {
            enabled: self.hub.enabled(),
            url,
            devices: self.hub.devices(),
            output: self.hub.output_name(),
        }
    }
}

#[derive(Serialize)]
pub struct Status {
    enabled: bool,
    /// Absent while the server is not running.
    url: Option<String>,
    devices: Vec<DeviceInfo>,
    output: Option<String>,
}

#[derive(Serialize)]
pub struct Pairing {
    url: String,
    /// An SVG of the QR code for `url`.
    qr: String,
}

#[tauri::command]
pub async fn remote_status(app: AppHandle, remote: State<'_, Remote>) -> Result<Status> {
    // Opens it if there was no network at launch, or moves it to a new one.
    if let Err(e) = remote.start_if_enabled(&app).await {
        tracing::warn!("phone remote not started: {e}");
    }
    Ok(remote.status().await)
}

#[tauri::command]
pub async fn remote_set_enabled(
    app: AppHandle,
    remote: State<'_, Remote>,
    enabled: bool,
) -> Result<Status> {
    remote.hub.set_enabled(enabled)?;
    if enabled {
        if let Err(e) = remote.start_if_enabled(&app).await {
            // Not left "on" with nothing listening.
            remote.hub.set_enabled(false)?;
            return Err(e);
        }
    } else {
        remote.server.lock().await.take();
    }
    Ok(remote.status().await)
}

#[tauri::command]
pub async fn remote_pair(remote: State<'_, Remote>) -> Result<Pairing> {
    let base = remote
        .status()
        .await
        .url
        .ok_or_else(|| AppError::new(Code::InvalidInput, "The phone remote is off"))?;
    let url = format!("{base}/pair?code={}", remote.hub.new_pairing_code()?);
    let qr = qrcode::QrCode::new(url.as_bytes())
        .map_err(|e| AppError::new(Code::Internal, e.to_string()))?
        .render::<qrcode::render::svg::Color>()
        .min_dimensions(220, 220)
        .build();
    Ok(Pairing { url, qr })
}

#[tauri::command]
pub async fn remote_revoke(remote: State<'_, Remote>, id: String) -> Result<Status> {
    remote.hub.revoke(&id)?;
    Ok(remote.status().await)
}

#[tauri::command]
pub fn remote_publish(remote: State<Remote>, state: Snapshot) {
    remote.hub.publish(state);
}

#[tauri::command]
pub fn remote_audio(remote: State<Remote>, message: DeskAudio) -> Result<()> {
    remote.hub.audio(message)
}

/// "Play on this computer".
#[tauri::command]
pub fn remote_release(remote: State<Remote>) {
    remote.hub.release(true);
}
