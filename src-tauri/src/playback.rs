//! From a Track's id to its audio: on this computer first, else from its source.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use futures_util::StreamExt;
use tauri::{AppHandle, Manager};

use crate::downloads;
use crate::engine::media::{FetchError, Part};
use crate::error::{AppError, Code, Result};
use crate::files::{self, Audio, OnDisk};
use crate::origin::{is_spoken, Origin};
use crate::remote::server;
use crate::settings::Settings;
use crate::spoken;
use crate::stations;
use crate::stream::{MaxState, StreamInfo};
use crate::AppState;

/// Where downloads and cached songs come from. Never the signed-in resolver, so nothing
/// that Premium pays for is written down (ADR-0023).
pub struct Live {
    app: AppHandle,
    client: reqwest::Client,
}

impl Live {
    pub fn new(app: &AppHandle) -> Result<Self> {
        Ok(Self {
            app: app.clone(),
            client: crate::engine::http::Http::client()?,
        })
    }
}

#[async_trait]
impl downloads::Origin for Live {
    async fn stream(&self, source: &str, fresh: bool) -> Result<StreamInfo> {
        let state = self.app.state::<AppState>();
        if is_spoken(source) {
            let part = state.library.stored_part(source)?;
            return Ok(StreamInfo {
                url: part.url,
                mime_type: part.mime,
                bitrate: None,
                max: None,
            });
        }
        state.streams.resolve(source, fresh).await
    }

    async fn part(&self, url: &str, start: u64, len: u64) -> std::result::Result<Part, FetchError> {
        if !crate::remote::playable(url) {
            let web = &self.app.state::<Shows>().web;
            return spoken::web::part(web, url, start, len)
                .await
                .map(|(part, _)| part);
        }
        crate::engine::http::get(&self.client, url, start, len).await
    }
}

pub fn download_dir(state: &AppState) -> PathBuf {
    match state.settings.get().download_dir.trim() {
        "" => state.data_dir.join("downloads"),
        chosen => PathBuf::from(chosen),
    }
}

pub fn cache_limit(settings: &Settings) -> u64 {
    u64::from(settings.song_cache_mb) * 1024 * 1024
}

/// The whole audio of a Track, if it is on this computer.
pub(crate) fn on_disk(state: &AppState, id: &str, source: &str) -> Result<Option<OnDisk>> {
    if let Some(mut file) = state.library.downloaded(id, source)? {
        if !file.path.is_file() {
            // A portable Kumo moved to another drive takes its downloads along.
            if let Some(name) = file.path.file_name() {
                file.path = download_dir(state).join(name);
            }
        }
        if file.path.is_file() {
            return Ok(Some(file));
        }
    }
    state.library.cached_song(source)
}

/// Podcasts, audiobooks and Stations as they are fetched while playing.
pub struct Shows {
    pub web: reqwest::Client,
    pub tuned: stations::Tuned,
    /// The last few heard, so that the way to each is found only once.
    open: Mutex<Vec<(String, Arc<spoken::web::Remote>)>>,
}

/// The one playing, the one after it, and a few for a phone.
const OPEN: usize = 6;

impl Shows {
    pub fn new() -> Result<Self> {
        Ok(Self {
            web: spoken::web::client()?,
            tuned: Default::default(),
            open: Mutex::default(),
        })
    }

    fn remote(&self, state: &AppState, id: &str) -> Result<Arc<spoken::web::Remote>> {
        let mut open = self.open.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, remote)) = open.iter().find(|(known, _)| known == id) {
            return Ok(remote.clone());
        }
        let part = state.library.stored_part(id)?;
        let remote = spoken::web::Remote::new(self.web.clone(), part.url, part.mime);
        let remote = Arc::new(remote);
        if open.len() >= OPEN {
            open.remove(0);
        }
        open.push((id.to_string(), remote.clone()));
        Ok(remote)
    }
}

/// What is behind the address of `id`.
pub fn open(app: &AppHandle, id: &str) -> Result<Option<Arc<dyn Audio>>> {
    let state = &app.state::<AppState>();
    if Origin::of(id) == Origin::Local {
        let file = state.library.local_path(id)?;
        return Ok(file.map(|file| Arc::new(file) as Arc<dyn Audio>));
    }
    let source = state.library.source_of(id)?;
    if let Some(file) = on_disk(state, id, &source)? {
        return Ok(Some(Arc::new(file)));
    }
    if is_spoken(id) {
        return Ok(Some(app.state::<Shows>().remote(state, id)?));
    }
    Ok(state.cache.reader(&source))
}

/// A stream from Kumo's own address.
fn own(id: &str, mime_type: String) -> StreamInfo {
    StreamInfo {
        url: files::url(id),
        mime_type,
        bitrate: None,
        max: None,
    }
}

/// A cover at one of the sizes in `covers::SIZES`: from the web, or out of a local file.
pub async fn cover(state: &AppState, url: &str, size: u32) -> Result<Vec<u8>> {
    let none = || AppError::new(Code::NotFound, "No picture");
    if crate::covers::allowed(url) {
        return state.covers.get(url, size).await;
    }
    if Origin::of(url) != Origin::Local {
        if !crate::spotify::is_cover(url)
            && !state.shown.has(url)
            && !state.library.knows_cover(url)?
        {
            return Err(none());
        }
        return state.covers.from_web(url, size).await;
    }
    let id = url.split('?').next().unwrap_or_default();
    let file = state.library.local_path(id)?.ok_or_else(none)?;
    state.covers.made(url, size, || {
        crate::local::picture(&file.path)?.ok_or_else(none)
    })
}

/// The one place an id becomes a stream (ADR-0019). `fresh` when the last one failed.
pub async fn resolve(state: &AppState, shows: &Shows, id: &str, fresh: bool) -> Result<StreamInfo> {
    if Origin::of(id) == Origin::Local {
        let file = state
            .library
            .local_path(id)?
            .ok_or_else(|| AppError::new(Code::NotFound, "The file is not here any more"))?;
        let mut stream = own(id, file.mime);
        // The WebView has no ALAC decoder; this tells the frontend to use the native engine.
        if stream.mime_type.contains("alac") {
            stream.url.push_str("?native");
        }
        return Ok(stream);
    }
    if is_spoken(id) {
        let mime = match (fresh, on_disk(state, id, id)?) {
            (false, Some(file)) => file.mime,
            _ => state.library.stored_part(id)?.mime,
        };
        return Ok(own(id, mime));
    }
    let source = match Origin::of(id) {
        Origin::Youtube => state.library.source_of(id)?,
        Origin::Heard => crate::past::video_for(&state.library, &state.catalog, id).await?,
        Origin::Spotify => {
            let found = crate::spotify::find(&state.library, &state.catalog, id).await?;
            state.library.source_of(&found.video_id)?
        }
        _ => return tune(state, shows, id).await,
    };
    // A file that would not play is passed over.
    if let (false, Some(file)) = (fresh, on_disk(state, id, &source)?) {
        return Ok(own(id, file.mime));
    }
    let settings = state.settings.get();
    let stream = state
        .max
        .resolve(&state.streams, settings.max_quality, &source, fresh)
        .await?;
    if fresh || settings.song_cache_mb == 0 || stream.max == Some(MaxState::Max) {
        return Ok(stream);
    }
    state.cache.begin(&source, &stream);
    Ok(StreamInfo {
        url: files::url(id),
        ..stream
    })
}

/// The address of a Station, which the WebView plays by itself.
async fn tune(state: &AppState, shows: &Shows, id: &str) -> Result<StreamInfo> {
    let station = match stations::look_up(&shows.web, id).await {
        Ok(station) => station,
        // The directory may be away while the Station is not.
        Err(e) => state.library.station(id)?.ok_or(e)?,
    };
    shows.tuned.set(id, &station.url);
    let (web, id) = (shows.web.clone(), id.to_string());
    tauri::async_runtime::spawn(async move { stations::count(&web, &id).await });
    Ok(StreamInfo {
        url: station.url + stations::LIVE,
        mime_type: format!("audio/{}", station.codec.to_lowercase()),
        bitrate: Some(u64::from(station.bitrate) * 1000).filter(|b| *b > 0),
        max: None,
    })
}

/// The video whose audio `url` leads to.
pub fn video_of(state: &AppState, url: &str) -> Option<String> {
    match files::id_of(url) {
        Some(id) => state.library.source_of(&id).ok(),
        None => state.streams.video_of(url),
    }
}

/// `url`, or for one of Kumo's own addresses what is behind it.
pub fn local(app: &AppHandle, url: &str) -> Option<Arc<dyn Audio>> {
    let id = files::id_of(url)?;
    open(app, &id).unwrap_or_else(|e| {
        tracing::warn!("local audio: {e}");
        None
    })
}

/// Bytes read at once for a phone or a speaker.
const STEP: u64 = 256 * 1024;

/// Audio of Kumo's own, as a media server would send it to a phone or a speaker.
pub async fn serve(audio: Arc<dyn Audio>, range: Option<&str>) -> Result<server::Audio> {
    let failed = |e: FetchError| AppError::new(Code::Network, format!("{e:?}"));
    let total = audio.read(0, 1).await.map_err(failed)?.total;
    let slice = files::slice(range, total)
        .ok_or_else(|| AppError::new(Code::InvalidInput, "No such range"))?;
    let end = slice.from + slice.len;
    let mime = audio.mime();
    let body = futures_util::stream::unfold(Some(slice.from), move |at| {
        let audio = audio.clone();
        async move {
            let at = at.filter(|at| *at < end)?;
            match audio.read(at, STEP.min(end - at)).await {
                Ok(part) if part.bytes.is_empty() => None,
                Ok(part) => {
                    let next = at + part.bytes.len() as u64;
                    Some((Ok(part.bytes.into()), Some(next)))
                }
                Err(e) => Some((Err(std::io::Error::other(format!("{e:?}"))), None)),
            }
        }
    })
    .boxed();
    Ok(server::Audio {
        status: slice.status,
        content_type: Some(mime),
        content_length: Some(slice.len.to_string()),
        content_range: slice.content_range(),
        body,
    })
}

/// `kumo-audio://localhost/<id>`, for the WebView's audio element.
pub fn respond(
    ctx: tauri::UriSchemeContext<'_, tauri::Wry>,
    request: tauri::http::Request<Vec<u8>>,
    responder: tauri::UriSchemeResponder,
) {
    if crate::sign_in::is_page(ctx.webview_label()) {
        responder.respond(tauri::http::Response::new(Vec::new()));
        return;
    }
    let app: AppHandle = ctx.app_handle().clone();
    tauri::async_runtime::spawn(async move {
        let range = request
            .headers()
            .get("range")
            .and_then(|value| value.to_str().ok());
        let audio = local(&app, &request.uri().to_string());
        responder.respond(files::answer(range, audio).await);
    });
}
