//! Signing in, on Google's own page in a window of its own, and the DPAPI vault.
//!
//! The window has no capability, so its pages cannot call into Kumo, and it is private
//! (InPrivate), so its cookies are never written to disk by WebView2.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Manager, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

use super::{Cookies, Vault, ORIGIN};
use crate::error::{AppError, Code, Result};
use crate::AppState;

pub const WINDOW: &str = "youtube-signin";
const SIGN_IN_URL: &str = "https://accounts.google.com/ServiceLogin?service=youtube&continue=https%3A%2F%2Fwww.youtube.com%2Fsignin%3Faction_handle_signin%3Dtrue%26app%3Ddesktop%26next%3Dhttps%253A%252F%252Fmusic.youtube.com%252F";
const PATIENCE: Duration = Duration::from_secs(10 * 60);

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

/// The sign-in window's own WebView2 folder.
pub fn profile(data_dir: &Path) -> PathBuf {
    data_dir.join("signin-webview")
}

/// WebView2 can hold files for a moment after its window closed.
pub async fn remove_profile(dir: PathBuf) {
    for _ in 0..10 {
        match std::fs::remove_dir_all(&dir) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                tokio::time::sleep(Duration::from_millis(300)).await;
            }
            _ => return,
        }
    }
    tracing::warn!("the sign-in window's folder could not be removed yet");
}

pub fn close_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(WINDOW) {
        let _ = window.destroy();
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    supported: bool,
    signed_in: bool,
}

fn status(state: &AppState) -> Status {
    let store = state.max.store();
    Status {
        supported: store.supported(),
        signed_in: store.load().is_some(),
    }
}

#[tauri::command]
pub fn premium_status(state: State<AppState>) -> Status {
    status(&state)
}

/// Present while a sign-in is waiting, so there is only ever one.
static SIGNING_IN: AtomicBool = AtomicBool::new(false);

fn open(app: &AppHandle, profile: PathBuf) -> Result<WebviewWindow> {
    let fail = |e: tauri::Error| AppError::new(Code::Internal, e.to_string());
    let url = SIGN_IN_URL
        .parse()
        .map_err(|_| AppError::new(Code::Internal, "Bad sign-in address"))?;
    let mut window = WebviewWindowBuilder::new(app, WINDOW, WebviewUrl::External(url))
        .title("Google")
        .inner_size(520.0, 720.0)
        .data_directory(profile)
        .incognito(true)
        .on_navigation(|url| url.scheme() == "https" || url.as_str() == "about:blank");
    if let Some(address) = &app.state::<AppState>().webview_proxy {
        window = window.proxy_url(address.clone());
    }
    window.build().map_err(fail)
}

/// Waits until the window reaches YouTube Music signed in. `None` when it was closed.
async fn cookies_from(app: &AppHandle) -> Option<Cookies> {
    let started = std::time::Instant::now();
    while started.elapsed() < PATIENCE {
        tokio::time::sleep(Duration::from_secs(1)).await;
        let window = app.get_webview_window(WINDOW)?;
        let on_music = window.url().is_ok_and(|url| {
            url.scheme() == "https" && url.host_str() == Some("music.youtube.com")
        });
        if !on_music {
            continue;
        }
        // Read here, in an async command: WebView2 deadlocks in a synchronous one.
        let Ok(jar) = window.cookies_for_url(ORIGIN.parse().ok()?) else {
            continue;
        };
        let cookies = Cookies::from_jar(
            jar.iter()
                .map(|c| (c.name(), c.value(), c.domain().unwrap_or(""))),
        );
        if cookies.is_some() {
            return cookies;
        }
    }
    None
}

/// Returns signed out when the user closed the window instead.
#[tauri::command]
pub async fn premium_sign_in(app: AppHandle) -> Result<Status> {
    let state = app.state::<AppState>();
    if !state.max.store().supported() {
        return Err(AppError::new(Code::Internal, "Signing in needs Windows"));
    }
    if SIGNING_IN.swap(true, Ordering::SeqCst) {
        if let Some(window) = app.get_webview_window(WINDOW) {
            let _ = window.set_focus();
        }
        return Ok(status(&state));
    }
    let dir = profile(&state.data_dir);
    let result = match open(&app, dir.clone()) {
        Ok(_) => match cookies_from(&app).await {
            Some(cookies) => state.max.sign_in(cookies),
            None => Ok(()),
        },
        Err(e) => Err(e),
    };
    close_window(&app);
    remove_profile(dir).await;
    SIGNING_IN.store(false, Ordering::SeqCst);
    result.map(|()| status(&state))
}

#[tauri::command]
pub async fn premium_sign_out(app: AppHandle) -> Result<Status> {
    close_window(&app);
    let state = app.state::<AppState>();
    state.max.sign_out()?;
    remove_profile(profile(&state.data_dir)).await;
    Ok(status(&state))
}
