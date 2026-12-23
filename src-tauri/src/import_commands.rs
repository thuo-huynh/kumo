//! IPC for bringing in a playlist (`import.rs`).

use std::time::Duration;

use tauri::{Manager, State};
use tauri_plugin_dialog::DialogExt;

use crate::error::{AppError, Code, Result};
use crate::import::{self, Item, Job, Step};
use crate::library::Playlist;
use crate::spotify::{self, Saved};
use crate::AppState;

/// Between two searches, so an import does not hammer the Catalog.
const PACE: Duration = Duration::from_millis(400);

#[tauri::command]
pub fn import_file(state: State<AppState>, name: String, text: String) -> Result<Job> {
    let (name, items) = import::parse(&name, &text)?;
    state.library.start_import(&name, items)
}

/// A YouTube or YouTube Music playlist: its Tracks need no matching.
#[tauri::command]
pub async fn import_link(state: State<'_, AppState>, playlist_id: String) -> Result<Job> {
    let page = state.catalog.playlist(&playlist_id).await?;
    if page.tracks.is_empty() {
        return Err(AppError::new(Code::NotFound, "This playlist is empty"));
    }
    let items: Vec<Item> = page.tracks.into_iter().map(Item::found).collect();
    state.library.start_import(&page.playlist.title, items)
}

#[tauri::command]
pub fn import_current(state: State<AppState>) -> Result<Option<Job>> {
    state.library.current_import()
}

#[tauri::command]
pub async fn import_step(state: State<'_, AppState>, id: String) -> Result<Option<Step>> {
    tokio::time::sleep(PACE).await;
    import::step(&state.library, &state.catalog, &id).await
}

#[tauri::command]
pub fn import_choose(
    state: State<AppState>,
    id: String,
    index: usize,
    choice: Option<usize>,
) -> Result<()> {
    state.library.choose_import(&id, index, choice)
}

#[tauri::command]
pub fn import_save(
    app: tauri::AppHandle,
    state: State<AppState>,
    id: String,
    name: String,
) -> Result<Playlist> {
    let saved = state.library.save_import(&id, &name)?;
    crate::download_commands::library_changed(&app);
    Ok(saved)
}

#[tauri::command]
pub fn import_discard(state: State<AppState>) -> Result<()> {
    state.library.discard_import()
}

/// Asks for the zip Spotify sends, or files out of it. Nothing when the user picks none.
#[tauri::command]
pub async fn import_spotify(app: tauri::AppHandle) -> Result<Option<Job>> {
    let (send, receive) = tokio::sync::oneshot::channel();
    app.dialog()
        .file()
        .add_filter("Spotify", &["zip", "json"])
        .pick_files(move |files| {
            let _ = send.send(files);
        });
    let Some(files) = receive.await.ok().flatten() else {
        return Ok(None);
    };
    let files: Vec<_> = files
        .into_iter()
        .filter_map(|f| f.into_path().ok())
        .collect();
    tauri::async_runtime::spawn_blocking(move || {
        let (lists, items) = spotify::read(&files)?;
        let library = &app.state::<AppState>().library;
        library.start_lists("Spotify", lists, items).map(Some)
    })
    .await
    .map_err(|e| AppError::new(Code::Internal, e.to_string()))?
}

/// Which lists to bring in, in their order.
#[tauri::command]
pub fn import_lists(state: State<AppState>, id: String, on: Vec<bool>) -> Result<()> {
    state.library.choose_lists(&id, &on)
}

#[tauri::command]
pub fn import_save_lists(
    app: tauri::AppHandle,
    state: State<AppState>,
    id: String,
) -> Result<Saved> {
    let saved = state.library.save_lists(&id)?;
    crate::download_commands::library_changed(&app);
    Ok(saved)
}
