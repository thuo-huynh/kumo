//! Updates from the repository's GitHub releases. A build only installs what was signed
//! with the key matching `plugins.updater.pubkey`; with no key there, updates are off.

use serde::Serialize;
use tauri::{AppHandle, Runtime};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::error::{AppError, Code, Result};

#[derive(Serialize)]
pub struct Available {
    pub version: String,
}

/// The portable copy is replaced by hand: the installer would put a second Kumo elsewhere.
fn portable() -> bool {
    std::env::current_exe().is_ok_and(|exe| exe.with_file_name("portable").is_file())
}

fn configured<R: Runtime>(app: &AppHandle<R>) -> bool {
    let key = app
        .config()
        .plugins
        .0
        .get("updater")
        .and_then(|updater| updater.get("pubkey"))
        .and_then(|key| key.as_str());
    !portable() && key.is_some_and(|key| !key.is_empty())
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
