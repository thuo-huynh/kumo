//! IPC for the Spotify account.

use std::collections::HashMap;
use std::sync::atomic::AtomicBool;
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::Notify;

use super::account::session_in;
use super::sync;
use crate::error::{AppError, Code, Result};
use crate::library::now;
use crate::model::Track;
use crate::sign_in::Page;
use crate::AppState;

pub static PAGE: Page = Page {
    window: "spotify-signin",
    title: "Spotify",
    url: "https://accounts.spotify.com/en/login?continue=https%3A%2F%2Fopen.spotify.com%2F",
    folder: "spotify-signin-webview",
    waiting: AtomicBool::new(false),
};

const AFTER_START: Duration = Duration::from_secs(20);
const EVERY: Duration = Duration::from_secs(6 * 60 * 60);
/// After a failure that may pass.
const AGAIN: Duration = Duration::from_secs(15 * 60);

#[derive(Default, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Progress {
    running: bool,
    /// When the last sync since Kumo started ended well, in ms.
    synced_at: Option<i64>,
    error: Option<Code>,
    /// Playlists Spotify would not give.
    skipped: Vec<String>,
}

/// The sync that runs by itself.
#[derive(Default)]
pub struct Syncing {
    wake: Notify,
    progress: Mutex<Progress>,
}

impl Syncing {
    fn progress(&self) -> MutexGuard<'_, Progress> {
        self.progress.lock().unwrap_or_else(|e| e.into_inner())
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    supported: bool,
    signed_in: bool,
    name: String,
    sync: Progress,
}

fn status(app: &AppHandle) -> Status {
    let account = &app.state::<AppState>().spotify;
    let session = account.session();
    Status {
        supported: account.supported(),
        signed_in: session.is_some(),
        name: session.map(|s| s.name).unwrap_or_default(),
        sync: app.state::<Syncing>().progress().clone(),
    }
}

/// Something came to the Library, or gave way to the Catalog's copy.
pub fn library_changed(app: &AppHandle) {
    crate::download_commands::library_changed(app);
    let _ = app.emit("library", ());
}

async fn sync_once(app: &AppHandle, user: String) -> Result<Vec<String>> {
    let state = app.state::<AppState>();
    let started = Instant::now();
    let read = state.spotify.library().await?;
    let (lists, entries) = (read.lists.len(), read.items.len());
    tracing::info!(lists, entries, took = ?started.elapsed(), "Spotify read");
    let skipped = read.skipped.clone();
    // Signed out while it was read.
    if state.spotify.session().is_none_or(|s| s.user() != user) {
        return Ok(skipped);
    }
    let changes = sync::bring_in(&state.library, read)?;
    tracing::info!(changes, took = ?started.elapsed(), "Spotify library shown");
    if changes > 0 {
        library_changed(app);
    }
    Ok(skipped)
}

/// Syncs after a sign-in, when Kumo starts and every few hours, for as long as it runs.
pub async fn keep_up(app: AppHandle) {
    let syncing = app.state::<Syncing>();
    let mut wait = AFTER_START;
    loop {
        let _ = tokio::time::timeout(wait, syncing.wake.notified()).await;
        wait = EVERY;
        let Some(session) = app.state::<AppState>().spotify.session() else {
            continue;
        };
        {
            let mut progress = syncing.progress();
            *progress = Progress {
                running: true,
                synced_at: progress.synced_at,
                ..Progress::default()
            };
        }
        let ended = sync_once(&app, session.user().to_string()).await;
        let mut progress = syncing.progress();
        progress.running = false;
        match ended {
            Ok(skipped) => {
                tracing::info!(skipped = skipped.len(), "Spotify synced");
                progress.skipped = skipped;
                progress.synced_at = Some(now());
            }
            Err(e) => {
                tracing::warn!("Spotify not synced: {e}");
                if e.code == Code::Network {
                    wait = AGAIN;
                }
                progress.error = Some(e.code);
            }
        }
    }
}

#[tauri::command]
pub fn spotify_status(app: AppHandle) -> Status {
    status(&app)
}

/// Syncs now rather than in a few hours.
#[tauri::command]
pub fn spotify_sync(app: AppHandle) -> Status {
    if app.state::<Syncing>().progress().running {
        return status(&app);
    }
    begun(&app)
}

/// Starts a sync, or another one after the one that runs.
fn begun(app: &AppHandle) -> Status {
    let syncing = app.state::<Syncing>();
    syncing.wake.notify_one();
    let mut status = status(app);
    status.sync = Progress {
        running: true,
        ..Progress::default()
    };
    status
}

/// On Spotify's own page. Returns signed out when the user closed the window instead.
#[tauri::command]
pub async fn spotify_sign_in(app: AppHandle) -> Result<Status> {
    let state = app.state::<AppState>();
    if !state.spotify.supported() {
        return Err(AppError::new(Code::Internal, "Signing in needs Windows"));
    }
    let site = "https://open.spotify.com"
        .parse::<url::Url>()
        .map_err(|e| AppError::new(Code::Internal, e.to_string()))?;
    let found = PAGE
        .ask(&app, |window| {
            let jar = window.cookies_for_url(site.clone()).ok()?;
            session_in(
                jar.iter()
                    .map(|c| (c.name(), c.value(), c.domain().unwrap_or(""))),
            )
        })
        .await?;
    let Some(sp_dc) = found else {
        return Ok(status(&app));
    };
    state.spotify.sign_in(&sp_dc).await?;
    Ok(begun(&app))
}

/// With a cookie the user copied out of their browser.
#[tauri::command]
pub async fn spotify_use_cookie(app: AppHandle, cookie: String) -> Result<Status> {
    app.state::<AppState>().spotify.sign_in(&cookie).await?;
    Ok(begun(&app))
}

#[tauri::command]
pub async fn spotify_sign_out(app: AppHandle) -> Result<Status> {
    PAGE.close(&app);
    let state = app.state::<AppState>();
    state.spotify.sign_out().await?;
    *app.state::<Syncing>().progress() = Progress::default();
    Ok(status(&app))
}

/// The Catalog's copy of something the Library has only Spotify's address of. An Album or an
/// Artist comes in the shape of a Track.
#[tauri::command]
pub async fn spotify_find(app: AppHandle, id: String) -> Result<Track> {
    let state = app.state::<AppState>();
    let track = sync::find(&state.library, &state.catalog, &id).await?;
    library_changed(&app);
    Ok(track)
}

/// Which of `ids` the Catalog's copy is known of by now.
#[tauri::command]
pub fn spotify_found(app: AppHandle, ids: Vec<String>) -> Result<HashMap<String, Track>> {
    let library = &app.state::<AppState>().library;
    let mut found = HashMap::new();
    for id in ids {
        if let Some(track) = library.match_of(&id)? {
            found.insert(id, track);
        }
    }
    Ok(found)
}
