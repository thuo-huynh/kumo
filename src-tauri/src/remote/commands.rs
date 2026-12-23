//! The desktop's side of the Phone remote: IPC for the main window, and the real WebView,
//! frontend build and media server behind the server's interfaces.

use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use futures_util::StreamExt;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use super::server::{self, Assets, Audio, Server, Upstream};
use super::{is_lan, DeskAudio, DeskEvent, Desktop, DeviceInfo, Hub, Snapshot};
use crate::error::{AppError, Code, Result};
use crate::AppState;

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

pub(crate) struct Media(reqwest::Client, AppHandle);

impl Media {
    pub(crate) fn new(app: &AppHandle) -> Result<Self> {
        reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(10))
            .redirect(super::media_redirects())
            .build()
            .map(|client| Self(client, app.clone()))
            .map_err(|e| AppError::new(Code::Internal, e.to_string()))
    }
}

#[async_trait]
impl Upstream for Media {
    async fn get(&self, url: &str, range: Option<&str>) -> Result<Audio> {
        if let Some(audio) = crate::playback::local(&self.1, url) {
            return crate::playback::serve(audio, range).await;
        }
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

/// This machine's address on the network it reaches the world through.
pub(crate) fn lan_address() -> Result<IpAddr> {
    match super::address_towards(IpAddr::from([192, 0, 2, 1])) {
        Ok(ip) if is_lan(ip) && !ip.is_loopback() => Ok(ip),
        _ => Err(AppError::new(Code::Network, "No local network found")),
    }
}

/// The phone's audio: `Media`, with a new URL resolved when one expires.
struct PhoneMedia(Media, AppHandle);

#[async_trait]
impl Upstream for PhoneMedia {
    async fn get(&self, url: &str, range: Option<&str>) -> Result<Audio> {
        self.0.get(url, range).await
    }

    async fn refresh(&self, url: &str) -> Result<String> {
        let state = self.1.state::<AppState>();
        state.max.refresh(&state.streams, url).await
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
        let mut slot = self.server.lock().await;
        // Asked under the lock, so turning it off cannot slip between this and opening.
        if !self.hub.enabled() {
            return Ok(());
        }
        // Bound to the local network's address only, never to every interface.
        let ip = lan_address()?;
        if slot.as_ref().is_some_and(|s| s.address.ip() == ip) {
            return Ok(());
        }
        // Another network since it was opened: the old address leads nowhere.
        slot.take();
        let media = Arc::new(PhoneMedia(Media::new(app)?, app.clone()));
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
