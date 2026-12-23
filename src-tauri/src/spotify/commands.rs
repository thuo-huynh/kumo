//! IPC for the Spotify account.

use std::sync::atomic::AtomicBool;

use serde::Serialize;
use tauri::{AppHandle, Manager, State};

use super::account::session_in;
use crate::error::{AppError, Code, Result};
use crate::import::Job;
use crate::sign_in::Page;
use crate::AppState;

pub static PAGE: Page = Page {
    window: "spotify-signin",
    title: "Spotify",
    url: "https://accounts.spotify.com/en/login?continue=https%3A%2F%2Fopen.spotify.com%2F",
    folder: "spotify-signin-webview",
    waiting: AtomicBool::new(false),
};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    supported: bool,
    signed_in: bool,
    name: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Synced {
    job: Job,
    /// Playlists Spotify would not give.
    skipped: Vec<String>,
}

fn status(state: &AppState) -> Status {
    let session = state.spotify.session();
    Status {
        supported: state.spotify.supported(),
        signed_in: session.is_some(),
        name: session.map(|s| s.name).unwrap_or_default(),
    }
}

#[tauri::command]
pub fn spotify_status(state: State<AppState>) -> Status {
    status(&state)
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
    if let Some(sp_dc) = found {
        state.spotify.sign_in(&sp_dc).await?;
    }
    Ok(status(&state))
}

/// With a cookie the user copied out of their browser.
#[tauri::command]
pub async fn spotify_use_cookie(state: State<'_, AppState>, cookie: String) -> Result<Status> {
    state.spotify.sign_in(&cookie).await?;
    Ok(status(&state))
}

#[tauri::command]
pub async fn spotify_sign_out(app: AppHandle) -> Result<Status> {
    PAGE.close(&app);
    let state = app.state::<AppState>();
    state.spotify.sign_out().await?;
    Ok(status(&state))
}

/// Reads the account's library into an import. What was matched before stays matched.
#[tauri::command]
pub async fn spotify_sync(state: State<'_, AppState>) -> Result<Synced> {
    let mut library = state.spotify.library().await?;
    state.library.recall_matches(&mut library.items)?;
    let job = state
        .library
        .start_lists("Spotify", library.lists, library.items)?;
    Ok(Synced {
        job,
        skipped: library.skipped,
    })
}
