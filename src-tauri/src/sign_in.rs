//! Signing in on a service's own page, in a window of its own.
//!
//! The window has no capability, so its pages cannot call into Kumo, and it is private
//! (InPrivate), so its cookies are never written to disk by WebView2.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

use crate::error::{AppError, Code, Result};
use crate::AppState;

const PATIENCE: Duration = Duration::from_secs(10 * 60);

pub struct Page {
    /// The window's label.
    pub window: &'static str,
    pub title: &'static str,
    pub url: &'static str,
    /// The window's own WebView2 folder, in Kumo's.
    pub folder: &'static str,
    /// Set while a sign-in is waiting, so there is only ever one.
    pub waiting: AtomicBool,
}

const PAGES: [&Page; 2] = [
    &crate::premium::commands::PAGE,
    &crate::spotify::commands::PAGE,
];

/// Whether a window shows somebody else's page, which gets nothing of Kumo's.
pub fn is_page(label: &str) -> bool {
    PAGES.iter().any(|page| page.window == label)
}

pub fn close_all(app: &AppHandle) {
    for page in PAGES {
        page.close(app);
    }
}

/// Folders left behind only if Kumo stopped in the middle of a sign-in.
pub async fn sweep(data_dir: PathBuf) {
    for page in PAGES {
        page.remove_folder(&data_dir).await;
    }
}

impl Page {
    pub fn close(&self, app: &AppHandle) {
        if let Some(window) = app.get_webview_window(self.window) {
            let _ = window.destroy();
        }
    }

    /// WebView2 can hold files for a moment after its window closed.
    pub async fn remove_folder(&self, data_dir: &Path) {
        let dir = data_dir.join(self.folder);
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

    fn open(&self, app: &AppHandle) -> Result<()> {
        let state = app.state::<AppState>();
        let url = self
            .url
            .parse()
            .map_err(|_| AppError::new(Code::Internal, "Bad sign-in address"))?;
        let mut window = WebviewWindowBuilder::new(app, self.window, WebviewUrl::External(url))
            .title(self.title)
            .inner_size(520.0, 720.0)
            .data_directory(state.data_dir.join(self.folder))
            .incognito(true)
            .on_navigation(|url| url.scheme() == "https" || url.as_str() == "about:blank");
        if let Some(address) = &state.webview_proxy {
            window = window.proxy_url(address.clone());
        }
        window
            .build()
            .map(|_| ())
            .map_err(|e| AppError::new(Code::Internal, e.to_string()))
    }

    /// Shows the page until `read` finds the session in its window. `None` when the user
    /// closed it, or when a sign-in is already waiting, whose window then comes forward.
    pub async fn ask<T>(
        &self,
        app: &AppHandle,
        read: impl Fn(&WebviewWindow) -> Option<T>,
    ) -> Result<Option<T>> {
        if self.waiting.swap(true, Ordering::SeqCst) {
            if let Some(window) = app.get_webview_window(self.window) {
                let _ = window.set_focus();
            }
            return Ok(None);
        }
        let found = match self.open(app) {
            Ok(()) => Ok(self.wait(app, read).await),
            Err(e) => {
                tracing::warn!(window = self.window, "the sign-in window did not open: {e}");
                Err(e)
            }
        };
        self.close(app);
        self.remove_folder(&app.state::<AppState>().data_dir).await;
        self.waiting.store(false, Ordering::SeqCst);
        found
    }

    async fn wait<T>(
        &self,
        app: &AppHandle,
        read: impl Fn(&WebviewWindow) -> Option<T>,
    ) -> Option<T> {
        let started = std::time::Instant::now();
        while started.elapsed() < PATIENCE {
            tokio::time::sleep(Duration::from_secs(1)).await;
            // Read here, in an async command: WebView2 deadlocks in a synchronous one.
            let found = read(&app.get_webview_window(self.window)?);
            if found.is_some() {
                return found;
            }
        }
        None
    }
}
