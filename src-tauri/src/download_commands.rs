//! IPC for downloads and the song cache, and the worker that fetches in the background.

use std::collections::HashSet;
use std::path::PathBuf;
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_dialog::DialogExt;
use tokio::sync::Notify;

use crate::downloads::{self, Download, Job, KeptList, Outcome, ALONE};
use crate::error::{AppError, Code, Result};
use crate::model::Track;
use crate::origin::{is_spoken, is_youtube, Origin};
use crate::playback::{download_dir, Live};
use crate::AppState;

/// How long a network failure is waited out.
const OFFLINE: Duration = Duration::from_secs(30);

/// Tells the worker that something changed.
#[derive(Default)]
pub struct Wake(Notify);

impl Wake {
    pub fn wake(&self) {
        self.0.notify_one();
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Progress<'a> {
    video_id: &'a str,
    bytes: u64,
    total: Option<u64>,
}

/// The list changed; without what, as the frontend asks for it again.
pub fn changed(app: &AppHandle) {
    let _ = app.emit("downloads", ());
}

/// Audio a download can be made of, some of it after its copy in the Catalog is found.
fn fetchable(track: &Track) -> bool {
    let id = &track.video_id;
    (is_youtube(id) && !id.is_empty()) || is_spoken(id) || Origin::of(id) == Origin::Spotify
}

/// Deletes what nothing keeps any more, and fetches what is missing.
fn settle(app: &AppHandle) -> Result<()> {
    let state = app.state::<AppState>();
    for file in state.library.drop_unkept()? {
        downloads::delete(&file);
    }
    let covers: HashSet<String> = state
        .library
        .downloads()?
        .into_iter()
        .filter_map(|d| d.track.thumbnail_url)
        .collect();
    state.covers.keep_only(&covers);
    changed(app);
    app.state::<Wake>().wake();
    Ok(())
}

/// To be called after a Library playlist changed.
pub fn library_changed(app: &AppHandle) {
    let state = app.state::<AppState>();
    let sync = || -> Result<()> {
        if state.library.kept_lists()?.is_empty() {
            return Ok(());
        }
        state.library.sync_kept()?;
        settle(app)
    };
    if let Err(e) = sync() {
        tracing::warn!("kept playlists not followed: {e}");
    }
}

/// Fetches one download after another, for as long as Kumo runs.
pub async fn work(app: AppHandle) {
    let origin = match Live::new(&app) {
        Ok(origin) => origin,
        Err(e) => return tracing::error!("downloads: {e}"),
    };
    library_changed(&app);
    let wake = app.state::<Wake>();
    let state = app.state::<AppState>();
    // Those the network failed for in this round.
    let mut passed = HashSet::new();
    loop {
        let paused = state.settings.get().downloads_paused;
        let job = state.library.next_download(&passed).unwrap_or_else(|e| {
            tracing::error!("downloads: {e}");
            None
        });
        match job.filter(|_| !paused) {
            Some(job) => fetch(&app, &origin, &job, &mut passed).await,
            None if passed.is_empty() || paused => wake.0.notified().await,
            None => {
                passed.clear();
                let _ = tokio::time::timeout(OFFLINE, wake.0.notified()).await;
            }
        }
    }
}

async fn fetch(app: &AppHandle, origin: &Live, job: &Job, passed: &mut HashSet<String>) {
    let state = app.state::<AppState>();
    let id = &job.track.video_id;
    let dir = download_dir(&state);
    if Origin::of(id) == Origin::Spotify {
        match crate::spotify::find(&state.library, &state.catalog, id).await {
            // Downloaded next, by the id it has now.
            Ok(_) => crate::spotify::commands::library_changed(app),
            Err(e) => not_fetched(&state, id, &e, passed),
        }
        return changed(app);
    }
    let result = downloads::run(&state.library, origin, &dir, job, |bytes, total| {
        let _ = app.emit(
            "download-progress",
            Progress {
                video_id: id,
                bytes,
                total,
            },
        );
        !state.settings.get().downloads_paused
    })
    .await;
    match result {
        Ok(Outcome::Done { .. }) => {
            // The cover and lyrics too, for when there is no network. Neither is worth
            // failing the song for.
            if let Some(url) = &job.track.thumbnail_url {
                if let Err(e) = state.covers.keep(url).await {
                    tracing::info!("cover not kept: {e}");
                }
            }
            let words = if is_spoken(id) {
                crate::spoken_commands::all_texts(&state, id)
                    .await
                    .map(drop)
            } else {
                crate::commands::keep_lyrics(&state, &job.track).await
            };
            if let Err(e) = words {
                tracing::info!("lyrics not kept: {e}");
            }
        }
        Ok(Outcome::Stopped) => {}
        Err(e) => not_fetched(&state, id, &e, passed),
    }
    changed(app);
}

fn not_fetched(state: &AppState, id: &str, error: &AppError, passed: &mut HashSet<String>) {
    if error.code != Code::Network {
        tracing::warn!(video_id = id, "download failed: {error}");
        match state.library.download_failed(id, &error.message) {
            Ok(()) => return,
            Err(e) => tracing::error!("downloads: {e}"),
        }
    }
    passed.insert(id.to_string());
}

#[tauri::command]
pub fn downloads_list(state: State<AppState>) -> Result<Vec<Download>> {
    state.library.downloads()
}

/// Ids of the Tracks that play without a network.
#[tauri::command]
pub fn downloads_offline(state: State<AppState>) -> Result<Vec<String>> {
    state.library.playable_offline()
}

#[tauri::command]
pub fn downloads_add(app: AppHandle, state: State<AppState>, tracks: Vec<Track>) -> Result<()> {
    let tracks: Vec<Track> = tracks.into_iter().filter(fetchable).collect();
    state.library.keep_tracks(ALONE, &tracks, false)?;
    // Asked for again, one that failed gets another try.
    for track in &tracks {
        state.library.retry_downloads(Some(&track.video_id))?;
    }
    settle(&app)
}

#[tauri::command]
pub fn downloads_remove(app: AppHandle, state: State<AppState>, ids: Vec<String>) -> Result<()> {
    state.library.release_tracks(&ids)?;
    settle(&app)
}

#[tauri::command]
pub fn downloads_retry(app: AppHandle, state: State<AppState>, id: Option<String>) -> Result<()> {
    state.library.retry_downloads(id.as_deref())?;
    settle(&app)
}

#[tauri::command]
pub fn downloads_lists(state: State<AppState>) -> Result<Vec<KeptList>> {
    state.library.kept_lists()
}

/// Keeps a playlist or album. A Library playlist is followed from then on; for the others
/// this is called again with what they hold now.
#[tauri::command]
pub fn downloads_keep_list(
    app: AppHandle,
    state: State<AppState>,
    owner: String,
    name: String,
    tracks: Vec<Track>,
) -> Result<()> {
    let tracks: Vec<Track> = tracks.into_iter().filter(fetchable).collect();
    state.library.keep_list(&owner, &name)?;
    state.library.keep_tracks(&owner, &tracks, true)?;
    settle(&app)
}

#[tauri::command]
pub fn downloads_release_list(app: AppHandle, state: State<AppState>, owner: String) -> Result<()> {
    state.library.release_list(&owner)?;
    settle(&app)
}

/// Deletes every download.
#[tauri::command]
pub fn downloads_clear(app: AppHandle, state: State<AppState>) -> Result<()> {
    state.library.release_all()?;
    settle(&app)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Usage {
    downloads: u64,
    cache: u64,
    covers: u64,
    dir: PathBuf,
}

#[tauri::command]
pub fn downloads_usage(state: State<AppState>) -> Result<Usage> {
    Ok(Usage {
        downloads: state.library.downloaded_bytes()?,
        cache: state.library.cached_bytes()?,
        covers: state.covers.bytes(),
        dir: download_dir(&state),
    })
}

/// Empties the song cache; downloads stay.
#[tauri::command]
pub fn song_cache_clear(app: AppHandle, state: State<AppState>) -> Result<()> {
    state.cache.clear();
    state.library.trim_cache(0)?;
    changed(&app);
    Ok(())
}

/// Lets the user point at a folder; `None` when they changed their mind.
#[tauri::command]
pub async fn pick_folder(app: AppHandle) -> Option<PathBuf> {
    let (send, receive) = tokio::sync::oneshot::channel();
    app.dialog().file().pick_folder(move |folder| {
        let _ = send.send(folder);
    });
    receive.await.ok().flatten()?.into_path().ok()
}
