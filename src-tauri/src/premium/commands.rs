//! Signing in, on Google's own page in a window of its own (`sign_in.rs`), and the DPAPI vault.

use std::sync::atomic::AtomicBool;

use serde::Serialize;
use tauri::{AppHandle, Manager, State, WebviewWindow};

use super::{Cookies, Vault, ORIGIN};
use crate::error::{AppError, Code, Result};
use crate::sign_in::Page;
use crate::AppState;

pub static PAGE: Page = Page {
    window: "youtube-signin",
    title: "Google",
    url: "https://accounts.google.com/ServiceLogin?service=youtube&continue=https%3A%2F%2Fwww.youtube.com%2Fsignin%3Faction_handle_signin%3Dtrue%26app%3Ddesktop%26next%3Dhttps%253A%252F%252Fmusic.youtube.com%252F",
    folder: "signin-webview",
    waiting: AtomicBool::new(false),
};

/// Windows' DPAPI: what it seals only this Windows user can open.
pub struct Dpapi;

impl Vault for Dpapi {
    fn available(&self) -> bool {
        cfg!(windows)
    }

    #[cfg(windows)]
    fn seal(&self, plain: &[u8]) -> Result<Vec<u8>> {
        crate::win::dpapi::protect(plain)
    }

    #[cfg(windows)]
    fn open(&self, sealed: &[u8]) -> Result<Vec<u8>> {
        crate::win::dpapi::unprotect(sealed)
    }

    #[cfg(not(windows))]
    fn seal(&self, _plain: &[u8]) -> Result<Vec<u8>> {
        Err(AppError::new(Code::Internal, "Signing in needs Windows"))
    }

    #[cfg(not(windows))]
    fn open(&self, _sealed: &[u8]) -> Result<Vec<u8>> {
        Err(AppError::new(Code::Internal, "Signing in needs Windows"))
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    supported: bool,
    signed_in: bool,
    /// The session no longer works for writing listens into the history.
    history_refused: bool,
}

fn status(state: &AppState) -> Status {
    let store = state.max.store();
    Status {
        supported: store.supported(),
        signed_in: store.load().is_some(),
        history_refused: state.max.refused(),
    }
}

#[tauri::command]
pub fn premium_status(state: State<AppState>) -> Status {
    status(&state)
}

/// The session, once the window reached YouTube Music signed in.
fn cookies_in(window: &WebviewWindow) -> Option<Cookies> {
    let on_music = window
        .url()
        .is_ok_and(|url| url.scheme() == "https" && url.host_str() == Some("music.youtube.com"));
    if !on_music {
        return None;
    }
    let jar = window.cookies_for_url(ORIGIN.parse().ok()?).ok()?;
    Cookies::from_jar(
        jar.iter()
            .map(|c| (c.name(), c.value(), c.domain().unwrap_or(""))),
    )
}

/// Returns signed out when the user closed the window instead.
#[tauri::command]
pub async fn premium_sign_in(app: AppHandle) -> Result<Status> {
    let state = app.state::<AppState>();
    if !state.max.store().supported() {
        return Err(AppError::new(Code::Internal, "Signing in needs Windows"));
    }
    if let Some(cookies) = PAGE.ask(&app, cookies_in).await? {
        state.max.sign_in(cookies)?;
    }
    Ok(status(&state))
}

#[tauri::command]
pub async fn premium_sign_out(app: AppHandle) -> Result<Status> {
    PAGE.close(&app);
    let state = app.state::<AppState>();
    state.max.sign_out()?;
    PAGE.remove_folder(&state.data_dir).await;
    Ok(status(&state))
}
