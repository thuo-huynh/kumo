//! IPC for music files on this computer, and the watcher that keeps up with them.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use notify::{RecommendedWatcher, RecursiveMode, Watcher};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::sync::Notify;

use crate::error::{AppError, Code, Result};
use crate::local::{self, Edit, LocalFile};
use crate::model::Track;
use crate::AppState;

/// Copying an album makes many changes; they are looked at once it is quiet.
const QUIET: Duration = Duration::from_secs(2);

#[derive(Default)]
pub struct Watching {
    changed: Notify,
    watcher: Mutex<Option<RecommendedWatcher>>,
}

#[derive(Serialize)]
pub struct Folder {
    path: PathBuf,
    /// Not there now, as on a drive that was pulled out.
    missing: bool,
}

#[derive(Serialize)]
pub struct Local {
    folders: Vec<Folder>,
    files: Vec<LocalFile>,
}

fn internal(error: impl std::fmt::Display) -> AppError {
    AppError::new(Code::Internal, error.to_string())
}

/// Watches the folders as they now are. One that cannot be watched is still scanned at
/// launch and on request.
fn watch(app: &AppHandle) -> Result<()> {
    let handle = app.clone();
    let mut watcher =
        notify::recommended_watcher(move |event: notify::Result<notify::Event>| match event {
            // Reading a file, as playing it does, is not a change.
            Ok(event) if event.kind.is_access() => {}
            _ => handle.state::<Watching>().changed.notify_one(),
        })
        .map_err(internal)?;
    for folder in app.state::<AppState>().library.local_folders()? {
        if let Err(e) = watcher.watch(&folder, RecursiveMode::Recursive) {
            tracing::warn!("a music folder is not watched: {e}");
        }
    }
    *app.state::<Watching>()
        .watcher
        .lock()
        .unwrap_or_else(|e| e.into_inner()) = Some(watcher);
    Ok(())
}

async fn scan(app: &AppHandle) -> Result<()> {
    let _ = app.emit("local-scanning", true);
    let handle = app.clone();
    let done = tauri::async_runtime::spawn_blocking(move || -> Result<()> {
        let library = &handle.state::<AppState>().library;
        for folder in library.local_folders()? {
            let scan = library.scan_local(&folder)?;
            tracing::info!(?scan, "music folder scanned");
        }
        Ok(())
    })
    .await
    .map_err(internal)
    .and_then(|r| r);
    let _ = app.emit("local-scanning", false);
    done
}

/// Scans at launch and after every change, for as long as Kumo runs.
pub async fn keep_up(app: AppHandle) {
    if let Err(e) = watch(&app) {
        tracing::warn!("music folders are not watched: {e}");
    }
    loop {
        if let Err(e) = scan(&app).await {
            tracing::warn!("music folders: {e}");
        }
        let changed = &app.state::<Watching>().changed;
        changed.notified().await;
        while tokio::time::timeout(QUIET, changed.notified())
            .await
            .is_ok()
        {}
    }
}

/// After the folders themselves changed, as a restored backup may do.
pub fn folders_changed(app: &AppHandle) -> Result<()> {
    watch(app)?;
    app.state::<Watching>().changed.notify_one();
    Ok(())
}

#[tauri::command]
pub async fn local_list(state: State<'_, AppState>) -> Result<Local> {
    Ok(Local {
        folders: state
            .library
            .local_folders()?
            .into_iter()
            .map(|path| Folder {
                missing: !path.is_dir(),
                path,
            })
            .collect(),
        files: state.library.local_files()?,
    })
}

/// Lets the user point at a folder; false when they changed their mind.
#[tauri::command]
pub async fn local_add_folder(app: AppHandle, state: State<'_, AppState>) -> Result<bool> {
    let Some(folder) = crate::download_commands::pick_folder(app.clone()).await else {
        return Ok(false);
    };
    state.library.add_local_folder(&folder)?;
    watch(&app)?;
    scan(&app).await?;
    Ok(true)
}

/// Kumo forgets the folder; its files are not touched.
#[tauri::command]
pub fn local_remove_folder(app: AppHandle, state: State<AppState>, path: PathBuf) -> Result<()> {
    state.library.remove_local_folder(&path)?;
    watch(&app)
}

#[tauri::command]
pub async fn local_rescan(app: AppHandle) -> Result<()> {
    scan(&app).await
}

#[tauri::command]
pub async fn local_edit(app: AppHandle, id: String, edit: Edit) -> Result<()> {
    tauri::async_runtime::spawn_blocking(move || {
        let library = &app.state::<AppState>().library;
        let gone = || AppError::new(Code::NotFound, "The file is not here any more");
        // Only a file that Kumo may also play.
        library.local_path(&id)?.ok_or_else(gone)?;
        let file = library.local_file(&id)?.ok_or_else(gone)?;
        let path = Path::new(&file.path);
        local::write(path, &edit)?;
        library.refresh_local(Path::new(&file.folder), path, &id)?;
        Ok(())
    })
    .await
    .map_err(internal)?
}

/// Tracks in the Library and on this computer that `query` names.
#[tauri::command]
pub async fn library_search(state: State<'_, AppState>, query: String) -> Result<Vec<Track>> {
    state.library.search_own(&query)
}
