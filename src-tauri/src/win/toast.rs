//! The "now playing" notification, with the cover.

use std::path::Path;

use tauri_winrt_notification::{IconCrop, Toast};

const APP_ID: &str = "app.kumo.desktop";

/// Windows only shows toasts for a registered id. The installer's shortcut registers
/// it; this covers the portable build.
pub fn register() {
    let key = format!("Software\\Classes\\AppUserModelId\\{APP_ID}");
    let result = windows_registry::CURRENT_USER
        .create(key)
        .and_then(|key| key.set_string("DisplayName", "Kumo"));
    if let Err(e) = result {
        tracing::warn!("toast registration: {e}");
    }
}

pub fn show(title: &str, artists: &str, cover: Option<&Path>) -> Result<(), String> {
    let mut toast = Toast::new(APP_ID).title(title).text1(artists).sound(None);
    if let Some(cover) = cover {
        toast = toast.icon(cover, IconCrop::Square, "");
    }
    toast.show().map_err(|e| e.to_string())
}
