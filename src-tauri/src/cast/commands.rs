//! The desktop's side of casting: IPC for the main window, and the real WebView, resolver
//! and media server behind the session's interfaces.

use std::net::{IpAddr, SocketAddr};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use async_trait::async_trait;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use super::discovery::{self, Address, Found};
use super::proxy::{Proxy, Source};
use super::session::{CastEvent, Desktop, Session};
use super::{chromecast, upnp, Kind, Renderer, TrackMeta};
use crate::error::{AppError, Code, Result};
use crate::remote::commands::{Media, Remote};
use crate::remote::DeskAudio;
use crate::stream::{CachedResolver, StreamInfo, StreamResolver};
use crate::AppState;

const POLL: Duration = Duration::from_secs(1);

struct WebView(AppHandle);

impl Desktop for WebView {
    fn send(&self, event: CastEvent) {
        if let Err(e) = self.0.emit_to("main", "cast://event", event) {
            tracing::warn!("cast event: {e}");
        }
    }
}

/// The `mime` YouTube puts in its stream URLs.
fn mime_of(url: &str) -> String {
    url::Url::parse(url)
        .ok()
        .and_then(|u| {
            u.query_pairs()
                .find(|(name, _)| name == "mime")
                .map(|(_, value)| value.into_owned())
        })
        .unwrap_or_else(|| "audio/mp4".into())
}

struct Streams(AppHandle);

#[async_trait]
impl Source for Streams {
    async fn stream(&self, url: &str, aac: bool, fresh: bool) -> Result<StreamInfo> {
        let state = self.0.state::<AppState>();
        if let Some(audio) = crate::playback::local(&self.0, url) {
            let mime_type = audio.mime();
            // Only YouTube has the same audio in another format.
            let source = crate::playback::video_of(&state, url);
            return match source.filter(|id| crate::origin::is_youtube(id)) {
                Some(source) if aac && mime_type != "audio/mp4" => {
                    state.streams.resolve_aac(&source).await
                }
                _ => Ok(StreamInfo {
                    url: url.into(),
                    mime_type,
                    bitrate: None,
                    max: None,
                }),
            };
        }
        // A speaker is never handed a URL from a signed-in request.
        let fresh = fresh || state.max.issued(url);
        pick(&state.streams, url, aac, fresh).await
    }
}

/// The Player's own URL when the device can play it and it still works; otherwise one
/// resolved for the same video.
async fn pick<R: StreamResolver>(
    streams: &CachedResolver<R>,
    url: &str,
    aac: bool,
    fresh: bool,
) -> Result<StreamInfo> {
    let mime_type = mime_of(url);
    if !fresh && (!aac || mime_type == "audio/mp4") {
        return Ok(StreamInfo {
            url: url.into(),
            mime_type,
            bitrate: None,
            max: None,
        });
    }
    let video = streams
        .video_of(url)
        .ok_or_else(|| AppError::new(Code::Stream, "The stream URL expired"))?;
    if !aac {
        return streams.resolve(&video, true).await;
    }
    let stream = streams.resolve_aac(&video).await?;
    if !stream.mime_type.starts_with("audio/mp4") {
        return Err(AppError::new(
            Code::Stream,
            "No audio this speaker can play",
        ));
    }
    Ok(stream)
}

#[derive(Default)]
pub struct Casting {
    found: Mutex<Vec<Found>>,
    session: Mutex<Option<Session>>,
    sessions: AtomicU64,
}

impl Casting {
    fn session(&self) -> MutexGuard<'_, Option<Session>> {
        self.session.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn found(&self) -> MutexGuard<'_, Vec<Found>> {
        self.found.lock().unwrap_or_else(|e| e.into_inner())
    }
}

#[derive(Serialize)]
pub struct DeviceInfo {
    id: String,
    name: String,
    kind: Kind,
}

#[derive(Serialize)]
pub struct Connected {
    session: u64,
    name: String,
    /// The device's own volume, which the Player takes over.
    volume: Option<f64>,
}

#[tauri::command]
pub async fn cast_discover(casting: State<'_, Casting>) -> Result<Vec<DeviceInfo>> {
    let (chromecasts, upnp) = tokio::join!(discovery::chromecasts(), async {
        discovery::upnp(crate::remote::commands::lan_address()?).await
    });
    // One way of looking failing does not hide what the other found.
    let mut found = match (chromecasts, upnp) {
        (Err(e), Err(_)) => return Err(e),
        (a, b) => [a, b]
            .into_iter()
            .flat_map(|list| {
                list.unwrap_or_else(|e| {
                    tracing::warn!("cast discovery: {e}");
                    Vec::new()
                })
            })
            .collect::<Vec<_>>(),
    };
    found.sort_by_key(|f| f.name.to_lowercase());
    let list = found
        .iter()
        .map(|f| DeviceInfo {
            id: f.id.clone(),
            name: f.name.clone(),
            kind: f.kind,
        })
        .collect();
    *casting.found() = found;
    Ok(list)
}

/// This machine's address on the network the device is on.
fn address_towards(device: IpAddr) -> Result<IpAddr> {
    crate::remote::address_towards(device).map_err(|e| AppError::new(Code::Network, e.to_string()))
}

async fn open(address: &Address) -> Result<Box<dyn Renderer>> {
    match address {
        Address::Chromecast(address) => Ok(Box::new(chromecast::connect(*address).await?)),
        Address::Upnp(location) => Ok(Box::new(upnp::Upnp::open(location).await?)),
    }
}

/// Only devices found by `cast_discover` can be named, so the WebView cannot point Kumo
/// at an address of its own.
#[tauri::command]
pub async fn cast_connect(
    app: AppHandle,
    casting: State<'_, Casting>,
    remote: State<'_, Remote>,
    id: String,
) -> Result<Connected> {
    let device = casting
        .found()
        .iter()
        .find(|f| f.id == id)
        .cloned()
        .ok_or_else(|| AppError::new(Code::InvalidInput, "That device is gone"))?;
    // One device at a time.
    casting.session().take();
    let mut renderer = open(&device.address).await?;
    let volume = renderer.current_volume().await.ok();
    let ip = device
        .address
        .ip()
        .ok_or_else(|| AppError::new(Code::Network, "Not a device on this network"))?;
    let proxy = Proxy::start(
        SocketAddr::new(address_towards(ip)?, 0),
        ip,
        renderer.needs_aac(),
        Arc::new(Media::new(&app)?),
        Arc::new(Streams(app.clone())),
    )
    .await?;
    // The sound leaves a phone before it goes to the device.
    remote.hub.release(true);
    let session = casting.sessions.fetch_add(1, Ordering::SeqCst) + 1;
    *casting.session() = Some(Session::start(
        session,
        renderer,
        proxy,
        Arc::new(WebView(app.clone())),
        POLL,
    ));
    Ok(Connected {
        session,
        name: device.name,
        volume,
    })
}

#[tauri::command]
pub fn cast_disconnect(casting: State<Casting>, session: u64) {
    let mut current = casting.session();
    if current.as_ref().is_some_and(|s| s.id == session) {
        current.take();
    }
}

/// Not `async`, so engine calls arrive in the order sent.
#[tauri::command]
pub fn cast_audio(
    casting: State<Casting>,
    session: u64,
    message: DeskAudio,
    track: Option<TrackMeta>,
) {
    if let Some(current) = casting.session().as_ref().filter(|s| s.id == session) {
        current.send(message, track);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fake;

    #[async_trait]
    impl StreamResolver for Fake {
        async fn resolve(&self, video_id: &str) -> Result<StreamInfo> {
            Ok(StreamInfo {
                url: format!("https://x/{video_id}?mime=audio%2Fwebm"),
                mime_type: "audio/webm".into(),
                bitrate: None,
                max: None,
            })
        }
        async fn resolve_aac(&self, video_id: &str) -> Result<StreamInfo> {
            Ok(StreamInfo {
                url: format!("https://x/{video_id}.m4a"),
                mime_type: "audio/mp4".into(),
                bitrate: None,
                max: None,
            })
        }
    }

    #[tokio::test]
    async fn speakers_get_aac_of_the_same_video() {
        let streams = CachedResolver::new(Fake, Duration::from_secs(60), 4);
        let playing = streams.resolve("song", false).await.unwrap().url;
        let same = pick(&streams, &playing, false, false).await.unwrap();
        assert_eq!(
            (same.url.as_str(), same.mime_type.as_str()),
            (playing.as_str(), "audio/webm")
        );
        let aac = pick(&streams, &playing, true, false).await.unwrap();
        assert_eq!(aac.url, "https://x/song.m4a");
        assert!(
            pick(&streams, "https://x/unknown?mime=audio%2Fwebm", true, false)
                .await
                .is_err()
        );
    }
}
