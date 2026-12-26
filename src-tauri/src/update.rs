//! Updates from the repository's GitHub releases. A build only installs what was signed
//! with the key matching `plugins.updater.pubkey`; with no key there, updates are off.

use std::path::PathBuf;

use serde::Serialize;
use tauri::{AppHandle, Runtime};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::error::{AppError, Code, Result};

#[derive(Serialize)]
pub struct Available {
    pub version: String,
}

/// The folder of a portable copy, which has a file named `portable` beside the program.
/// It is replaced by hand: the installer would put a second Kumo elsewhere.
pub fn portable() -> Option<PathBuf> {
    let folder = std::env::current_exe().ok()?.parent()?.to_path_buf();
    folder.join("portable").is_file().then_some(folder)
}

fn configured<R: Runtime>(app: &AppHandle<R>) -> bool {
    let key = app
        .config()
        .plugins
        .0
        .get("updater")
        .and_then(|updater| updater.get("pubkey"))
        .and_then(|key| key.as_str());
    portable().is_none() && key.is_some_and(|key| !key.is_empty())
}

async fn find<R: Runtime>(app: &AppHandle<R>) -> Result<Option<Update>> {
    if !configured(app) {
        return Ok(None);
    }
    let failed = |e: tauri_plugin_updater::Error| AppError::new(Code::Network, e.to_string());
    app.updater().map_err(failed)?.check().await.map_err(failed)
}

pub async fn check<R: Runtime>(app: &AppHandle<R>) -> Result<Option<Available>> {
    Ok(find(app).await?.map(|update| Available {
        version: update.version,
    }))
}

/// Downloads, verifies and installs; the installer closes Kumo and opens the new one.
pub async fn install<R: Runtime>(app: &AppHandle<R>) -> Result<()> {
    let Some(update) = find(app).await? else {
        return Err(AppError::new(Code::NotFound, "No update to install"));
    };
    update
        .download_and_install(|_, _| {}, || {})
        .await
        .map_err(|e| AppError::new(Code::Internal, e.to_string()))?;
    app.restart();
}
