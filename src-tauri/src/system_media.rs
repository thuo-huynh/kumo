//! Media keys and the Windows media flyout for the native engine. With the WebView2
//! engine the WebView does this itself, but it only does while it is the one playing.

use serde::Deserialize;
use tauri::AppHandle;

use crate::error::Result;

/// What the media flyout shows.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(not(windows), allow(dead_code))]
pub struct NowPlaying {
    pub title: String,
    pub artists: String,
    pub album: String,
    pub cover_url: Option<String>,
    pub playing: bool,
    /// Seconds.
    pub position: f64,
    pub duration: f64,
}

/// `None` takes Kumo out of the flyout.
#[tauri::command]
pub async fn media_controls(app: AppHandle, now: Option<NowPlaying>) -> Result<()> {
    #[cfg(windows)]
    {
        use tauri::Manager;
        let cover = match now.as_ref().and_then(|n| n.cover_url.as_deref()) {
            Some(url) => app
                .state::<crate::AppState>()
                .covers
                .get(url, crate::covers::SIZES[2])
                .await
                .ok(),
            None => None,
        };
        crate::win::smtc::update(&app, now, cover);
    }
    #[cfg(not(windows))]
    let _ = (app, now);
    Ok(())
}
