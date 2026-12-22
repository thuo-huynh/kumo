//! Thin IPC wrappers: validate, call a service, return `{ code, message }` errors.

use serde::{de::DeserializeOwned, Serialize};
use tauri::{Manager, State};
use tauri_plugin_notification::NotificationExt;

use crate::accent::{self, Accent, Mode};
use crate::backup;
use crate::catalog::Filter;
use crate::error::{AppError, Code, Result};
use crate::library::{Playlist, PlaylistPage};
use crate::lyrics::{self, Candidate, Lyrics};
use crate::model::*;
use crate::settings::Settings;
use crate::sponsor::{self, Segment};
use crate::stream::StreamInfo;
use crate::AppState;

/// A cached page older than this is not shown, even while offline.
const CACHE_MAX_AGE_MS: i64 = 30 * 24 * 60 * 60 * 1000;

fn required<'a>(value: &'a str, name: &str) -> Result<&'a str> {
    let value = value.trim();
    if value.is_empty() || value.len() > 512 {
        return Err(AppError::new(Code::InvalidInput, format!("Invalid {name}")));
    }
    Ok(value)
}

/// Stores a freshly loaded Catalog page for the next launch. A cache problem is
/// never a reason to fail the request.
fn remember<T: Serialize>(state: &AppState, key: &str, page: Result<T>) -> Result<T> {
    let page = page?;
    if let Ok(json) = serde_json::to_string(&page) {
        if let Err(e) = state.library.cache_put(key, &json) {
            tracing::warn!("catalog cache write failed: {e}");
        }
    }
    Ok(page)
}

fn recall<T: DeserializeOwned>(state: &AppState, key: &str) -> Option<T> {
    let json = state.library.cache_get(key, CACHE_MAX_AGE_MS).ok()??;
    serde_json::from_str(&json).ok()
}

/// The last saved copy of a Catalog page, so it can show before the network answers.
#[tauri::command]
fn catalog_cached(state: State<AppState>, key: String) -> Option<serde_json::Value> {
    recall(&state, &key)
}

#[tauri::command]
async fn catalog_home(state: State<'_, AppState>) -> Result<Vec<HomeShelf>> {
    let page = state.catalog.home().await;
    remember(&state, "home", page)
}

#[tauri::command]
async fn catalog_search(
    state: State<'_, AppState>,
    query: String,
    filter: Option<Filter>,
) -> Result<SearchResults> {
    state.catalog.search(&query, filter).await
}

#[tauri::command]
async fn catalog_artist(state: State<'_, AppState>, channel_id: String) -> Result<ArtistPage> {
    let id = required(&channel_id, "channelId")?;
    let page = state.catalog.artist(id).await;
    remember(&state, &format!("artist:{id}"), page)
}

#[tauri::command]
async fn catalog_album(state: State<'_, AppState>, browse_id: String) -> Result<AlbumPage> {
    let id = required(&browse_id, "browseId")?;
    let page = state.catalog.album(id).await;
    remember(&state, &format!("album:{id}"), page)
}

#[tauri::command]
async fn catalog_playlist(
    state: State<'_, AppState>,
    playlist_id: String,
) -> Result<CatalogPlaylistPage> {
    let id = required(&playlist_id, "playlistId")?;
    let page = state.catalog.playlist(id).await;
    remember(&state, &format!("playlist:{id}"), page)
}

#[tauri::command]
async fn stream_resolve(
    state: State<'_, AppState>,
    video_id: String,
    fresh: Option<bool>,
) -> Result<StreamInfo> {
    let id = required(&video_id, "videoId")?;
    let result = state.streams.resolve(id, fresh.unwrap_or(false)).await;
    if let Err(error) = &result {
        tracing::warn!(video_id = id, "playback failed: {error:?}");
    }
    result
}

/// The audio element failed after the URL was resolved; only the WebView knows.
#[tauri::command]
fn playback_failed(video_id: String, message: String) {
    tracing::warn!(?video_id, ?message, "playback failed");
}

#[derive(Serialize)]
struct Liked {
    liked: bool,
}

#[tauri::command]
fn library_liked_toggle(state: State<AppState>, track: Track) -> Result<Liked> {
    state
        .library
        .toggle_liked(&track)
        .map(|liked| Liked { liked })
}

#[tauri::command]
fn library_liked_list(state: State<AppState>) -> Result<Vec<Track>> {
    state.library.liked()
}

#[tauri::command]
fn library_playlists_list(state: State<AppState>) -> Result<Vec<Playlist>> {
    state.library.playlists()
}

#[tauri::command]
fn library_playlist_get(state: State<AppState>, id: String) -> Result<PlaylistPage> {
    state.library.playlist(&id)
}

#[tauri::command]
fn library_playlist_create(state: State<AppState>, name: String) -> Result<Playlist> {
    state.library.create_playlist(&name)
}

#[tauri::command]
fn library_playlist_rename(state: State<AppState>, id: String, name: String) -> Result<()> {
    state.library.rename_playlist(&id, &name)
}

#[tauri::command]
fn library_playlist_delete(state: State<AppState>, id: String) -> Result<()> {
    state.library.delete_playlist(&id)
}

#[tauri::command]
fn library_playlist_add_track(state: State<AppState>, id: String, track: Track) -> Result<bool> {
    state.library.add_track(&id, &track)
}

#[tauri::command]
fn library_playlist_remove_track(
    state: State<AppState>,
    id: String,
    video_id: String,
) -> Result<()> {
    state.library.remove_track(&id, &video_id)
}

#[tauri::command]
fn library_playlist_reorder(
    state: State<AppState>,
    id: String,
    video_ids: Vec<String>,
) -> Result<()> {
    state.library.reorder(&id, &video_ids)
}

#[tauri::command]
fn library_saved_album_toggle(state: State<AppState>, album: AlbumSummary) -> Result<bool> {
    state.library.toggle_saved_album(&album)
}

#[tauri::command]
fn library_saved_albums_list(state: State<AppState>) -> Result<Vec<AlbumSummary>> {
    state.library.saved_albums()
}

#[tauri::command]
fn library_followed_artist_toggle(state: State<AppState>, artist: ArtistSummary) -> Result<bool> {
    state.library.toggle_followed_artist(&artist)
}

#[tauri::command]
fn library_followed_artists_list(state: State<AppState>) -> Result<Vec<ArtistSummary>> {
    state.library.followed_artists()
}

#[tauri::command]
fn settings_get(state: State<AppState>) -> Settings {
    state.settings.get()
}

#[tauri::command]
fn settings_set(app: tauri::AppHandle, state: State<AppState>, settings: Settings) -> Result<()> {
    state.settings.set(&settings)?;
    // Saved either way: a tray or autostart problem must not lose the choice.
    crate::desktop::apply(&app, &settings).map_err(|e| AppError::new(Code::Internal, e))
}

/// A Windows notification for the Track that just started.
#[tauri::command]
fn notify_track(app: tauri::AppHandle, title: String, artists: String) -> Result<()> {
    app.notification()
        .builder()
        .title(title)
        .body(artists)
        .show()
        .map_err(|e| AppError::new(Code::Internal, e.to_string()))
}

#[tauri::command]
async fn accent_from_cover(
    state: State<'_, AppState>,
    cover_url: String,
    mode: Mode,
) -> Result<Accent> {
    let key = (cover_url, mode == Mode::Light);
    let cached = state
        .accents
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(&key)
        .cloned();
    if let Some(accent) = cached {
        return Ok(accent);
    }
    let bytes = state.covers.get(&key.0, 120).await?;
    let accent = accent::extract(&bytes, mode)?;
    state
        .accents
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(key, accent.clone());
    Ok(accent)
}

#[tauri::command]
async fn lyrics_get(state: State<'_, AppState>, track: Track) -> Result<Lyrics> {
    required(&track.video_id, "videoId")?;
    lyrics::load(&state.lyrics, &state.library, &track).await
}

#[tauri::command]
async fn lyrics_candidates(state: State<'_, AppState>, track: Track) -> Result<Vec<Candidate>> {
    lyrics::candidates(&state.lyrics, &track).await
}

#[tauri::command]
async fn lyrics_choose(state: State<'_, AppState>, video_id: String, id: i64) -> Result<()> {
    let video_id = required(&video_id, "videoId")?;
    lyrics::choose(&state.lyrics, &state.library, video_id, id).await
}

#[tauri::command]
fn lyrics_import(state: State<AppState>, video_id: String, text: String) -> Result<()> {
    lyrics::import(&state.library, required(&video_id, "videoId")?, &text)
}

#[tauri::command]
fn lyrics_set_offset(state: State<AppState>, video_id: String, offset_ms: i64) -> Result<()> {
    lyrics::set_offset(&state.library, required(&video_id, "videoId")?, offset_ms)
}

#[tauri::command]
fn lyrics_set_disabled(state: State<AppState>, video_id: String, disabled: bool) -> Result<()> {
    lyrics::set_disabled(&state.library, required(&video_id, "videoId")?, disabled)
}

/// Writes a share card into Pictures\Kumo and returns where it went.
#[tauri::command]
fn lyrics_save_card(app: tauri::AppHandle, png: Vec<u8>) -> Result<String> {
    if png.len() > 8 * 1024 * 1024 || !png.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Err(AppError::new(Code::InvalidInput, "Not a share card image"));
    }
    let dir = app
        .path()
        .picture_dir()
        .map_err(|e| AppError::new(Code::Internal, e.to_string()))?
        .join("Kumo");
    std::fs::create_dir_all(&dir)?;
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S%3f");
    let path = dir.join(format!("lyrics-{stamp}.png"));
    std::fs::write(&path, png)?;
    Ok(path.to_string_lossy().into_owned())
}

#[tauri::command]
async fn catalog_releases(
    state: State<'_, AppState>,
    browse_id: String,
    params: String,
) -> Result<Vec<AlbumSummary>> {
    let browse_id = required(&browse_id, "browseId")?;
    state
        .catalog
        .releases(browse_id, required(&params, "params")?)
        .await
}

#[tauri::command]
async fn catalog_track(state: State<'_, AppState>, video_id: String) -> Result<Track> {
    state.catalog.track(required(&video_id, "videoId")?).await
}

#[tauri::command]
async fn sponsor_segments(state: State<'_, AppState>, video_id: String) -> Result<Vec<Segment>> {
    sponsor::segments(&state.web, required(&video_id, "videoId")?).await
}

/// Saves a backup into Documents\Kumo and returns where it went.
#[tauri::command]
fn backup_export(app: tauri::AppHandle, state: State<AppState>) -> Result<String> {
    let dir = app
        .path()
        .document_dir()
        .map_err(|e| AppError::new(Code::Internal, e.to_string()))?
        .join("Kumo");
    let path = backup::export(&state.library, &state.settings, &dir)?;
    Ok(path.to_string_lossy().into_owned())
}

#[tauri::command]
fn backup_restore(app: tauri::AppHandle, state: State<AppState>, data: Vec<u8>) -> Result<()> {
    let restored = backup::restore(&state.library, &state.settings, &data, &state.data_dir)?;
    if let Err(e) = crate::desktop::apply(&app, &restored) {
        tracing::warn!("restored, but could not apply Windows settings: {e}");
    }
    Ok(())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AppInfo {
    name: &'static str,
    version: &'static str,
    data_dir: String,
}

#[tauri::command]
fn app_info(state: State<AppState>) -> AppInfo {
    AppInfo {
        name: "Kumo",
        version: env!("CARGO_PKG_VERSION"),
        data_dir: state.data_dir.to_string_lossy().into_owned(),
    }
}

pub fn handler() -> impl Fn(tauri::ipc::Invoke) -> bool + Send + Sync + 'static {
    tauri::generate_handler![
        app_info,
        catalog_cached,
        catalog_home,
        catalog_search,
        catalog_artist,
        catalog_album,
        catalog_playlist,
        stream_resolve,
        playback_failed,
        library_liked_toggle,
        library_liked_list,
        library_playlists_list,
        library_playlist_get,
        library_playlist_create,
        library_playlist_rename,
        library_playlist_delete,
        library_playlist_add_track,
        library_playlist_remove_track,
        library_playlist_reorder,
        library_saved_album_toggle,
        library_saved_albums_list,
        library_followed_artist_toggle,
        library_followed_artists_list,
        settings_get,
        settings_set,
        notify_track,
        accent_from_cover,
        lyrics_get,
        lyrics_candidates,
        lyrics_choose,
        lyrics_import,
        lyrics_set_offset,
        lyrics_set_disabled,
        lyrics_save_card,
        catalog_releases,
        catalog_track,
        sponsor_segments,
        backup_export,
        backup_restore,
    ]
}
