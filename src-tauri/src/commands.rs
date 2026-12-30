//! Thin IPC wrappers: validate, call a service, return `{ code, message }` errors.

use serde::{de::DeserializeOwned, Serialize};
use tauri::{AppHandle, Manager, State};

use crate::about::{self, About};
use crate::accent::{self, Accent, Mode};
use crate::backup;
use crate::catalog::Filter;
use crate::credits::{self, Credits};
use crate::discord;
use crate::download_commands::{library_changed, Wake};
use crate::error::{AppError, Code, Result};
use crate::export;
use crate::import;
use crate::library::{Block, Playlist, PlaylistPage};
use crate::lyrics::LyricsSource;
use crate::lyrics::{self, Candidate, Lyrics};
use crate::model::*;
use crate::netease::NetEase;
use crate::origin::{is_music, is_youtube, Origin};
use crate::publish;
use crate::romanize;
use crate::settings::LyricsOrder;
use crate::settings::{Language, Settings};
use crate::sponsor::{self, Segment};
use crate::stream::StreamInfo;
use crate::titles::OnYouTube;
use crate::upcoming::{self, Upcoming};
use crate::youtube_lyrics::YouTubeMusic;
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
async fn catalog_home(
    state: State<'_, AppState>,
    language: Language,
    country: String,
) -> Result<Vec<HomeShelf>> {
    let country = country_code(&country)?;
    let page = state.catalog.home(language, country).await;
    remember(&state, &format!("home:{}:{country}", language.code()), page)
}

/// What a country listens to; empty where YouTube Music has no Charts for it.
#[tauri::command]
async fn catalog_country(
    state: State<'_, AppState>,
    language: Language,
    country: String,
) -> Result<Vec<CatalogItem>> {
    let country = country_code(&country)?;
    let page = state.catalog.country(country, language).await;
    remember(
        &state,
        &format!("country:{}:{country}", language.code()),
        page,
    )
}

fn country_code(country: &str) -> Result<&str> {
    if crate::region::is_code(country) {
        return Ok(country);
    }
    Err(AppError::new(Code::InvalidInput, "Not a country"))
}

/// Artists that the listeners of one also like.
#[tauri::command]
async fn catalog_similar(
    state: State<'_, AppState>,
    channel_id: String,
) -> Result<Vec<ArtistSummary>> {
    let id = required(&channel_id, "channelId")?;
    let page = state.catalog.similar(id).await;
    remember(&state, &format!("similar:{id}"), page)
}

#[tauri::command]
async fn catalog_search(
    state: State<'_, AppState>,
    query: String,
    filter: Option<Filter>,
) -> Result<SearchResults> {
    state.catalog.search(&query, filter).await
}

/// Uploads of any kind, for a Track whose own audio is wrong.
#[tauri::command]
async fn catalog_videos(state: State<'_, AppState>, query: String) -> Result<Vec<Track>> {
    state.catalog.videos(&query).await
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

/// Whether the video whose audio plays for a Track has a moving picture.
#[tauri::command]
async fn video_has_picture(state: State<'_, AppState>, video_id: String) -> Result<bool> {
    let source = source_with_video(&state, &video_id)?;
    crate::videos::has_picture(&state.catalog, &source).await
}

/// Only a picture, without sound; the engine goes on playing that (ADR-0021).
#[tauri::command]
async fn video_stream(
    state: State<'_, AppState>,
    video_id: String,
    fresh: bool,
) -> Result<StreamInfo> {
    let source = source_with_video(&state, &video_id)?;
    state.pictures.resolve(&source, fresh).await
}

#[tauri::command]
async fn video_find(state: State<'_, AppState>, track: Track) -> Result<crate::videos::Found> {
    crate::videos::find(&state.catalog, &track).await
}

fn source_with_video(state: &AppState, id: &str) -> Result<String> {
    let source = state.library.source_of(required(id, "videoId")?)?;
    if crate::origin::is_youtube(&source) {
        return Ok(source);
    }
    Err(AppError::new(Code::NotFound, "This is not a video"))
}

#[tauri::command]
async fn stream_resolve(
    app: AppHandle,
    state: State<'_, AppState>,
    shows: State<'_, crate::playback::Shows>,
    video_id: String,
    fresh: Option<bool>,
) -> Result<StreamInfo> {
    let id = required(&video_id, "videoId")?;
    let result = crate::playback::resolve(&state, &shows, id, fresh.unwrap_or(false)).await;
    if let Err(error) = &result {
        tracing::warn!(video_id = id, "playback failed: {error:?}");
    } else if Origin::of(id) == Origin::Spotify {
        crate::spotify::commands::library_changed(&app);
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
fn library_liked_toggle(app: AppHandle, state: State<AppState>, track: Track) -> Result<Liked> {
    let liked = state.library.toggle_liked(&track)?;
    // A Like made during a Private session does not teach the taste.
    state
        .library
        .teach_taste("like", &track.video_id, state.history.is_private())?;
    library_changed(&app);
    Ok(Liked { liked })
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
fn library_playlist_delete(app: AppHandle, state: State<AppState>, id: String) -> Result<()> {
    state.library.delete_playlist(&id)?;
    library_changed(&app);
    Ok(())
}

#[tauri::command]
fn library_playlist_add_track(
    app: AppHandle,
    state: State<AppState>,
    id: String,
    track: Track,
) -> Result<bool> {
    let added = state.library.add_track(&id, &track)?;
    library_changed(&app);
    Ok(added)
}

#[tauri::command]
fn library_playlist_remove_track(
    app: AppHandle,
    state: State<AppState>,
    id: String,
    video_id: String,
) -> Result<()> {
    state.library.remove_track(&id, &video_id)?;
    library_changed(&app);
    Ok(())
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
fn source_get(state: State<AppState>, video_id: String) -> Result<String> {
    state.library.source_of(required(&video_id, "videoId")?)
}

#[tauri::command]
fn source_set(
    app: AppHandle,
    state: State<AppState>,
    video_id: String,
    source_id: Option<String>,
) -> Result<()> {
    let source = match &source_id {
        Some(source) => Some(required(source, "sourceId")?),
        None => None,
    };
    let id = required(&video_id, "videoId")?;
    state.library.set_source(id, source)?;
    // A download of the other audio is fetched again.
    if let Some(old) = state.library.redo_download(id)? {
        crate::downloads::delete(&old);
        app.state::<Wake>().wake();
    }
    Ok(())
}

#[tauri::command]
fn blocks_list(state: State<AppState>) -> Result<Vec<Block>> {
    state.library.blocks()
}

#[tauri::command]
fn block_add(
    state: State<AppState>,
    kind: String,
    id: String,
    name: String,
    days: Option<u32>,
) -> Result<()> {
    state.library.block(&kind, &id, &name, days)?;
    state
        .library
        .teach_taste("block", &id, state.history.is_private())
}

#[tauri::command]
fn block_remove(state: State<AppState>, kind: String, id: String) -> Result<()> {
    state.library.unblock(&kind, &id)
}

#[tauri::command]
async fn song_credits(video_id: String) -> Result<Option<Credits>> {
    let id = required(&video_id, "videoId")?;
    if !is_youtube(id) {
        return Ok(None);
    }
    credits::fetch(id).await
}

/// What is known about a song and the songs around it. Only asked when the user opens it.
#[tauri::command]
async fn song_about(state: State<'_, AppState>, track: Track) -> Result<About> {
    if !is_music(&track.video_id) {
        return Ok(About::default());
    }
    let key = format!("about:{}", track.video_id);
    if let Some(about) = recall(&state, &key) {
        return Ok(about);
    }
    let (about, whole) = about::find(&about::Live(state.web.clone()), &track).await?;
    // Nothing found is asked again next time: somebody may have written about it.
    if whole && !about.is_empty() {
        return remember(&state, &key, Ok(about));
    }
    Ok(about)
}

/// The Catalog's copy of a song known only by its name; `None` when it is not surely there.
#[tauri::command]
async fn song_named(
    state: State<'_, AppState>,
    title: String,
    artists: Vec<String>,
) -> Result<Option<Track>> {
    let mut item = import::Item {
        title: required(&title, "title")?.to_string(),
        artists,
        ..Default::default()
    };
    import::settle(&state.catalog, &mut item).await?;
    let sure = item.status == import::Status::Sure;
    Ok(item.candidates.into_iter().next().filter(|_| sure))
}

/// One artist a call: MusicBrainz asks for a second between requests.
#[tauri::command]
async fn upcoming_releases(state: State<'_, AppState>, artist: String) -> Result<Vec<Upcoming>> {
    upcoming::fetch(&state.web, required(&artist, "artist")?).await
}

#[tauri::command]
async fn update_check(app: AppHandle) -> Result<Option<crate::update::Available>> {
    crate::update::check(&app).await
}

#[tauri::command]
async fn update_install(app: AppHandle) -> Result<()> {
    crate::update::install(&app).await
}

#[tauri::command]
fn settings_get(state: State<AppState>) -> Settings {
    state.settings.get()
}

/// Leaves the colours showing where the next installer finds them.
#[tauri::command]
fn installer_look_set(state: State<AppState>, look: crate::installer_look::Look) -> Result<()> {
    look.keep(&state.data_dir)
}

#[tauri::command]
fn settings_set(app: AppHandle, state: State<AppState>, settings: Settings) -> Result<()> {
    let upstream = match settings.proxy.as_str() {
        "" => None,
        value => Some(crate::proxy::parse(value)?),
    };
    state.settings.set(&settings)?;
    // Another proxy applies at once; turning one on or off needs a restart.
    if let (Some(relay), Some(upstream)) = (&state.relay, upstream) {
        relay.set(upstream);
    }
    crate::engine::ipc::apply(&app);
    app.state::<Wake>().wake();
    state
        .library
        .trim_cache(crate::playback::cache_limit(&settings))?;
    // Saved either way: a tray or autostart problem must not lose the choice.
    let applied = crate::desktop::apply(&app, &settings);
    if let Err(e) = crate::desktop::hotkeys(&app, settings.global_hotkeys) {
        // Left on, every later change of a setting would fail the same way.
        if e.code == Code::HotkeyTaken {
            state.settings.set(&Settings {
                global_hotkeys: false,
                ..settings
            })?;
        }
        return Err(e);
    }
    applied.map_err(|e| AppError::new(Code::Internal, e))
}

/// The global hotkeys another program holds, while they are on.
#[tauri::command]
fn hotkeys_taken(app: AppHandle, state: State<AppState>) -> Vec<String> {
    if state.settings.get().global_hotkeys {
        crate::desktop::hotkeys_taken(&app)
    } else {
        Vec::new()
    }
}

#[tauri::command]
async fn proxy_test(proxy: String) -> Result<()> {
    crate::proxy::test(&proxy, "www.youtube.com", 443).await
}

/// A notification for the Track that just started, with its cover where possible.
#[tauri::command]
async fn notify_track(
    app: AppHandle,
    state: State<'_, AppState>,
    title: String,
    artists: String,
    cover_url: Option<String>,
) -> Result<()> {
    let internal = |e: String| AppError::new(Code::Internal, e);
    #[cfg(windows)]
    {
        let cover = match cover_url {
            Some(url) => toast_cover(&state, &url).await.ok(),
            None => None,
        };
        crate::win::toast::show(&title, &artists, cover.as_deref()).map_err(internal)?;
    }
    #[cfg(not(windows))]
    {
        use tauri_plugin_notification::NotificationExt;
        let _ = (state, cover_url);
        app.notification()
            .builder()
            .title(title)
            .body(artists)
            .show()
            .map_err(|e| internal(e.to_string()))?;
    }
    let _ = app;
    Ok(())
}

/// Toasts take a file, and only PNG or JPEG.
#[cfg(windows)]
async fn toast_cover(state: &AppState, url: &str) -> Result<std::path::PathBuf> {
    // Only the sizes in `SIZES` are served.
    let bytes = crate::playback::cover(state, url, crate::covers::SIZES[2]).await?;
    let path = state.data_dir.join("cache").join("toast.png");
    image::load_from_memory(&bytes)
        .and_then(|image| image.save(&path))
        .map_err(|e| AppError::new(Code::Internal, e.to_string()))?;
    Ok(path)
}

/// What the taskbar buttons should look like.
#[tauri::command]
fn playback_state(app: AppHandle, playing: bool, has_track: bool) {
    #[cfg(windows)]
    crate::win::taskbar::update(&app, playing, has_track);
    #[cfg(not(windows))]
    let _ = (app, playing, has_track);
}

/// Colours the window and tray icons with the Accent.
#[tauri::command]
fn icon_accent(app: AppHandle, state: State<AppState>, color: String) -> Result<()> {
    let color = accent::parse_hex(&color)
        .ok_or_else(|| AppError::new(Code::InvalidInput, "Not a colour"))?;
    crate::desktop::tint_icons(&app, color, state.settings.get().tray_mono)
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
    let bytes = crate::playback::cover(&state, &key.0, 120).await?;
    let accent = accent::extract(&bytes, mode)?;
    state
        .accents
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(key, accent.clone());
    Ok(accent)
}

/// The lyrics services in the user's order.
fn sources(state: &AppState) -> Vec<Box<dyn LyricsSource>> {
    let lrclib = || Box::new(lyrics::Lrclib(state.lyrics.0.clone())) as Box<dyn LyricsSource>;
    let netease = || Box::new(NetEase(state.lyrics.0.clone())) as Box<dyn LyricsSource>;
    let youtube = || Box::new(YouTubeMusic(state.lyrics.0.clone())) as Box<dyn LyricsSource>;
    match state.settings.get().lyrics_order {
        LyricsOrder::Lrclib => vec![lrclib(), youtube()],
        LyricsOrder::YoutubeLrclib => vec![youtube(), lrclib()],
        LyricsOrder::LrclibOnly => vec![lrclib()],
        LyricsOrder::LrclibNetease => vec![lrclib(), youtube(), netease()],
        LyricsOrder::NeteaseLrclib => vec![netease(), lrclib(), youtube()],
    }
}

#[tauri::command]
async fn lyrics_get(state: State<'_, AppState>, track: Track) -> Result<Lyrics> {
    required(&track.video_id, "videoId")?;
    lyrics::load(
        &sources(&state),
        &OnYouTube(state.lyrics.0.clone()),
        &state.library,
        &track,
    )
    .await
}

/// Puts a download's lyrics where they are found without a network.
pub(crate) async fn keep_lyrics(state: &AppState, track: &Track) -> Result<()> {
    lyrics::load(
        &sources(state),
        &OnYouTube(state.lyrics.0.clone()),
        &state.library,
        track,
    )
    .await
    .map(drop)
}

/// Lines in Latin letters; reading the dictionary is kept off the async threads.
#[tauri::command]
async fn lyrics_romanize(lines: Vec<String>) -> Result<Vec<Option<String>>> {
    if lines.len() > 2000 || lines.iter().map(String::len).sum::<usize>() > 100_000 {
        return Err(AppError::new(Code::InvalidInput, "Too much text"));
    }
    tauri::async_runtime::spawn_blocking(move || romanize::romanize(&lines))
        .await
        .map_err(|e| AppError::new(Code::Internal, e.to_string()))
}

/// Publishes the stored synced lyrics of `track` for everyone; the UI asks first.
#[tauri::command]
async fn lyrics_publish(state: State<'_, AppState>, track: Track) -> Result<()> {
    let id = required(&track.video_id, "videoId")?;
    let stored = state.library.lyrics(id)?.unwrap_or_default();
    publish::publish(&state.web, &track, &stored).await
}

#[tauri::command]
async fn lyrics_candidates(state: State<'_, AppState>, track: Track) -> Result<Vec<Candidate>> {
    lyrics::candidates(&sources(&state), &track).await
}

#[tauri::command]
async fn lyrics_choose(state: State<'_, AppState>, video_id: String, id: i64) -> Result<()> {
    let video_id = required(&video_id, "videoId")?;
    let netease = NetEase(state.lyrics.0.clone());
    let youtube = YouTubeMusic(state.lyrics.0.clone());
    let source: &dyn LyricsSource = match id {
        YouTubeMusic::ID => &youtube,
        id if NetEase::owns(id) => &netease,
        _ => &state.lyrics,
    };
    lyrics::choose(source, &state.library, video_id, id).await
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
pub(crate) fn save_card(app: &AppHandle, png: &[u8], name: &str) -> Result<String> {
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
    let path = dir.join(format!("{name}-{stamp}.png"));
    std::fs::write(&path, png)?;
    Ok(path.to_string_lossy().into_owned())
}

#[tauri::command]
fn lyrics_save_card(app: AppHandle, png: Vec<u8>) -> Result<String> {
    save_card(&app, &png, "lyrics")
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
    let id = required(&video_id, "videoId")?;
    if !is_youtube(id) {
        return Err(AppError::new(Code::InvalidInput, "Not a YouTube video"));
    }
    state.catalog.track(id).await
}

#[tauri::command]
async fn sponsor_segments(state: State<'_, AppState>, video_id: String) -> Result<Vec<Segment>> {
    let id = required(&video_id, "videoId")?;
    if !is_youtube(id) {
        return Ok(Vec::new());
    }
    sponsor::segments(&state.web, id).await
}

/// Saves a backup into Documents\Kumo and returns where it went.
#[tauri::command]
fn backup_export(app: AppHandle, state: State<AppState>) -> Result<String> {
    let dir = app
        .path()
        .document_dir()
        .map_err(|e| AppError::new(Code::Internal, e.to_string()))?
        .join("Kumo");
    let path = backup::export(&state.library, &state.settings, &dir)?;
    Ok(path.to_string_lossy().into_owned())
}

/// Writes a list of Tracks into Documents\Kumo for another app and returns where it went.
#[tauri::command]
async fn export_tracks(
    app: AppHandle,
    state: State<'_, AppState>,
    name: String,
    format: export::Format,
    mut tracks: Vec<Track>,
) -> Result<String> {
    // Such a file is nothing but addresses; the others say what a song is by its name.
    if format == export::Format::M3u8 {
        let spotify = |t: &&mut Track| Origin::of(&t.video_id) == Origin::Spotify;
        for track in tracks.iter_mut().filter(spotify) {
            match crate::spotify::find(&state.library, &state.catalog, &track.video_id).await {
                Ok(found) => *track = found,
                Err(e) if e.code == Code::NotFound => {}
                Err(e) => return Err(e),
            }
        }
        crate::spotify::commands::library_changed(&app);
    }
    let dir = app
        .path()
        .document_dir()
        .map_err(|e| AppError::new(Code::Internal, e.to_string()))?
        .join("Kumo");
    let path = export::save(&dir, format, &name, &tracks)?;
    Ok(path.to_string_lossy().into_owned())
}

/// What Discord should show now; `None` while paused or stopped.
#[tauri::command]
fn discord_update(
    state: State<AppState>,
    presence: State<discord::Presence>,
    mut activity: Option<discord::Activity>,
) {
    let settings = state.settings.get();
    if let Some(activity) = activity.as_mut().filter(|_| !settings.discord_jam) {
        activity.jam = None;
    }
    if !settings.discord_presence || state.history.is_private() {
        presence.clear();
    } else {
        presence.show(settings.language, activity);
    }
}

#[tauri::command]
fn backup_restore(app: AppHandle, state: State<AppState>, data: Vec<u8>) -> Result<()> {
    let restored = backup::restore(&state.library, &state.settings, &data, &state.data_dir)?;
    // The output, crossfeed and the device's headphone profile, as they now are.
    crate::engine::ipc::apply(&app);
    crate::engine::ipc::retune(&app);
    library_changed(&app);
    if let Err(e) = crate::local_commands::folders_changed(&app) {
        tracing::warn!("restored, but music folders are not watched: {e}");
    }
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
        catalog_country,
        catalog_similar,
        catalog_search,
        catalog_artist,
        catalog_videos,
        catalog_album,
        catalog_playlist,
        stream_resolve,
        video_has_picture,
        video_stream,
        video_find,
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
        installer_look_set,
        hotkeys_taken,
        update_check,
        update_install,
        song_credits,
        song_about,
        song_named,
        upcoming_releases,
        source_get,
        source_set,
        blocks_list,
        block_add,
        block_remove,
        proxy_test,
        notify_track,
        playback_state,
        icon_accent,
        accent_from_cover,
        lyrics_get,
        crate::station_commands::station_search,
        crate::station_commands::station_countries,
        crate::station_commands::station_favourites,
        crate::station_commands::station_save,
        crate::station_commands::station_on_air,
        crate::station_commands::station_listen,
        crate::station_commands::station_leave,
        crate::spoken_commands::spoken_search,
        crate::spoken_commands::spoken_books,
        crate::spoken_commands::spoken_chart,
        crate::spoken_commands::spoken_book_list,
        crate::region::region,
        crate::spoken_commands::spoken_open,
        crate::spoken_commands::spoken_show,
        crate::spoken_commands::spoken_save,
        crate::spoken_commands::spoken_shelf,
        crate::spoken_commands::spoken_heard,
        crate::spoken_commands::spoken_set_heard,
        crate::spoken_commands::spoken_details,
        crate::spoken_commands::spoken_captions,
        crate::spoken_commands::open_link,
        crate::local_commands::local_list,
        crate::local_commands::local_add_folder,
        crate::local_commands::local_remove_folder,
        crate::local_commands::local_rescan,
        crate::local_commands::local_edit,
        crate::local_commands::library_search,
        crate::download_commands::downloads_list,
        crate::download_commands::downloads_offline,
        crate::download_commands::downloads_add,
        crate::download_commands::downloads_remove,
        crate::download_commands::downloads_retry,
        crate::download_commands::downloads_lists,
        crate::download_commands::downloads_keep_list,
        crate::download_commands::downloads_release_list,
        crate::download_commands::downloads_clear,
        crate::download_commands::downloads_usage,
        crate::download_commands::song_cache_clear,
        crate::download_commands::pick_folder,
        lyrics_candidates,
        lyrics_romanize,
        lyrics_publish,
        crate::recognize::recognize_start,
        crate::recognize::recognize_stop,
        lyrics_choose,
        lyrics_import,
        lyrics_set_offset,
        lyrics_set_disabled,
        lyrics_save_card,
        catalog_releases,
        catalog_track,
        sponsor_segments,
        backup_export,
        export_tracks,
        discord_update,
        crate::invites::jam_take_invite,
        crate::scrobble_commands::scrobble_status,
        crate::scrobble_commands::scrobble_sign_in,
        crate::scrobble_commands::scrobble_sign_out,
        crate::scrobble_commands::scrobble_now_playing,
        crate::scrobble_commands::lastfm_start,
        crate::scrobble_commands::lastfm_finish,
        crate::import_commands::import_file,
        crate::import_commands::import_link,
        crate::import_commands::import_current,
        crate::import_commands::import_step,
        crate::import_commands::import_choose,
        crate::import_commands::import_save,
        crate::import_commands::import_spotify,
        crate::import_commands::import_lists,
        crate::import_commands::import_save_lists,
        crate::import_commands::import_discard,
        backup_restore,
        crate::engine::ipc::engine_load,
        crate::engine::ipc::engine_prepare,
        crate::engine::ipc::engine_play,
        crate::engine::ipc::engine_pause,
        crate::engine::ipc::engine_seek,
        crate::engine::ipc::engine_volume,
        crate::engine::ipc::engine_sound,
        crate::engine::ipc::engine_speed,
        crate::engine::ipc::output_devices,
        crate::engine::ipc::engine_visualize,
        crate::headphones::headphones_list,
        crate::headphones::headphones_import,
        crate::headphones::headphones_delete,
        crate::headphones::headphones_assign,
        crate::system_media::media_controls,
        crate::data_commands::history_record,
        crate::data_commands::history_clear,
        crate::data_commands::history_page,
        crate::data_commands::searches_list,
        crate::data_commands::searches_add,
        crate::data_commands::searches_forget,
        crate::data_commands::stats_export,
        crate::data_commands::blend_export,
        crate::data_commands::blend_import,
        crate::data_commands::history_import,
        crate::data_commands::history_private_get,
        crate::data_commands::history_private_set,
        crate::data_commands::queues_load,
        crate::data_commands::queues_save,
        crate::data_commands::queues_position,
        crate::data_commands::stats_get,
        crate::data_commands::stats_save_card,
        crate::data_commands::rules_list,
        crate::data_commands::rules_get,
        crate::data_commands::rules_preview,
        crate::data_commands::rules_save,
        crate::data_commands::rules_delete,
        crate::data_commands::smart_lists_list,
        crate::data_commands::smart_lists_discovery,
        crate::data_commands::smart_lists_save,
        crate::data_commands::analysis_get,
        crate::data_commands::analysis_run,
        crate::fit_commands::lyrics_fit,
        crate::fit_commands::lyrics_fit_stop,
        crate::data_commands::analysis_stop,
        crate::remote::commands::remote_status,
        crate::remote::commands::remote_set_enabled,
        crate::remote::commands::remote_pair,
        crate::remote::commands::remote_revoke,
        crate::remote::commands::remote_publish,
        crate::remote::commands::remote_audio,
        crate::remote::commands::remote_release,
        crate::jam::commands::jam_host,
        crate::jam::commands::jam_join,
        crate::jam::commands::jam_leave,
        crate::jam::commands::jam_permission,
        crate::jam::commands::jam_publish,
        crate::jam::commands::jam_add,
        crate::jam::commands::jam_blend,
        crate::radio::commands::radio_for,
        crate::radio::commands::radio_build,
        crate::radio::commands::radio_enhance,
        crate::radio::commands::radio_categories,
        crate::radio::commands::catalog_category,
        crate::radio::commands::taste_reset,
        crate::cast::commands::cast_discover,
        crate::cast::commands::cast_connect,
        crate::cast::commands::cast_disconnect,
        crate::cast::commands::cast_audio,
        crate::premium::commands::premium_status,
        crate::premium::commands::premium_sign_in,
        crate::premium::commands::premium_sign_out,
        crate::spotify::commands::spotify_status,
        crate::spotify::commands::spotify_sign_in,
        crate::spotify::commands::spotify_use_cookie,
        crate::spotify::commands::spotify_sign_out,
        crate::spotify::commands::spotify_sync,
        crate::spotify::commands::spotify_find,
        crate::spotify::commands::spotify_found,
        crate::spotify::commands::spotify_home,
        crate::spotify::commands::spotify_playlist,
    ]
}
