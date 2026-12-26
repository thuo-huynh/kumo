//! IPC for the user's own listening data.

use std::sync::Arc;

use tauri::{Emitter, Manager, State};
use tauri_plugin_dialog::DialogExt;

use crate::analysis::{self, TrackTone};
use crate::blend::{self, Blend, Summary};
use crate::engine::media::Cancel;

use crate::error::{AppError, Code, Result};
use crate::history::{Entry, PageOf, Play};
use crate::library::Playlist;
use crate::model::Track;
use crate::past::Outcome;
use crate::queues::SavedQueue;
use crate::rules::{Rule, RulePage, RulePlaylist};
use crate::scrobble_commands::Scrobbling;
use crate::smart_lists::{self, Filter, SmartLists};
use crate::stats::{self, Stats};
use crate::AppState;

#[tauri::command]
pub fn history_record(app: tauri::AppHandle, state: State<AppState>, play: Play) -> Result<()> {
    // Only what the history takes is scrobbled, so a Private session sends nothing.
    if !state.history.record(&state.library, &play)? {
        return Ok(());
    }
    if state.settings.get().youtube_history {
        let (app, play) = (app.clone(), play.clone());
        tauri::async_runtime::spawn(async move {
            app.state::<AppState>().max.listened(&play).await;
        });
    }
    if app.state::<Scrobbling>().queue(&state.library, &play)? {
        tauri::async_runtime::spawn(crate::scrobble_commands::send_waiting(app.clone()));
    }
    Ok(())
}

#[tauri::command]
pub fn history_clear(state: State<AppState>, from: Option<i64>, to: Option<i64>) -> Result<()> {
    state.library.clear_history(from, to)
}

/// Reads the files the user picks into the history; `None` when they changed their mind.
#[tauri::command]
pub async fn history_import(app: tauri::AppHandle) -> Result<Option<Outcome>> {
    let (send, receive) = tokio::sync::oneshot::channel();
    app.dialog()
        .file()
        .add_filter(
            "Spotify, Last.fm, ListenBrainz",
            &["zip", "json", "jsonl", "csv"],
        )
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
        app.state::<AppState>()
            .library
            .import_history(&files)
            .map(Some)
    })
    .await
    .map_err(|e| AppError::new(Code::Internal, e.to_string()))?
}

#[tauri::command]
pub fn history_private_get(state: State<AppState>) -> bool {
    state.history.is_private()
}

#[tauri::command]
pub fn history_private_set(app: tauri::AppHandle, state: State<AppState>, on: bool) {
    state.history.set_private(on);
    if on {
        app.state::<crate::discord::Presence>().clear();
    }
}

#[tauri::command]
pub fn queues_load(state: State<AppState>) -> Result<Vec<SavedQueue>> {
    state.library.queues()
}

#[tauri::command]
pub fn queues_save(state: State<AppState>, queues: Vec<SavedQueue>) -> Result<()> {
    state.library.save_queues(&queues)
}

#[tauri::command]
pub fn queues_position(state: State<AppState>, id: String, position_sec: f64) -> Result<()> {
    state.library.save_queue_position(&id, position_sec)
}

/// The listens in `from..to`, or all of them, by the computer's own clock.
#[tauri::command]
pub fn stats_get(state: State<AppState>, from: Option<i64>, to: Option<i64>) -> Result<Stats> {
    stats::compute(
        &state.library,
        from,
        to,
        &chrono::Local,
        chrono::Local::now().timestamp_millis(),
    )
}

/// Writes the listens in `from..to` as a spreadsheet and says where.
#[tauri::command]
pub fn stats_export(
    app: tauri::AppHandle,
    state: State<AppState>,
    from: Option<i64>,
    to: Option<i64>,
) -> Result<String> {
    let text = crate::export::history_csv(&state.library.listens(from, to)?, &chrono::Local);
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
    save_download(&app, &format!("kumo-history-{stamp}.csv"), text)
}

fn save_download(app: &tauri::AppHandle, name: &str, text: String) -> Result<String> {
    let dir = app
        .path()
        .download_dir()
        .map_err(|e| AppError::new(Code::Internal, e.to_string()))?;
    std::fs::create_dir_all(&dir)?;
    let path = dir.join(name);
    std::fs::write(&path, text)?;
    Ok(path.to_string_lossy().into_owned())
}

/// This side of a Blend. It stays in Rust: the WebView never holds it.
pub(crate) fn taste(state: &AppState) -> Result<Summary> {
    let filter = Filter {
        blocks: state.library.blocks()?,
        skip_explicit: state.settings.get().skip_explicit,
    };
    blend::summarize(&state.library, &filter)
}

/// Writes the taste summary for a friend to blend with, and says where.
#[tauri::command]
pub fn blend_export(app: tauri::AppHandle, state: State<AppState>, name: String) -> Result<String> {
    let text = blend::to_file(&name, taste(&state)?)?;
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
    save_download(&app, &format!("kumo-taste-{stamp}.json"), text)
}

/// Blends with the taste file the user picks; `None` when they changed their mind.
/// `name` is what this side is called on the Blend.
#[tauri::command]
pub async fn blend_import(app: tauri::AppHandle, name: String) -> Result<Option<Blend>> {
    let (send, receive) = tokio::sync::oneshot::channel();
    app.dialog()
        .file()
        .add_filter("Kumo", &["json"])
        .pick_file(move |file| {
            let _ = send.send(file);
        });
    let Some(path) = receive
        .await
        .ok()
        .flatten()
        .and_then(|f| f.into_path().ok())
    else {
        return Ok(None);
    };
    tauri::async_runtime::spawn_blocking(move || {
        let (friend, theirs) = blend::from_file(std::fs::File::open(path)?)?;
        let ours = taste(&app.state::<AppState>())?;
        Ok(Some(blend::blend([name, friend], &ours, &theirs)))
    })
    .await
    .map_err(|e| AppError::new(Code::Internal, e.to_string()))?
}

#[tauri::command]
pub fn history_page(state: State<AppState>, asked: PageOf) -> Result<Vec<Entry>> {
    state.library.history_page(&asked)
}

#[tauri::command]
pub fn searches_list(state: State<AppState>) -> Result<Vec<String>> {
    state.library.searches()
}

#[tauri::command]
pub fn searches_add(state: State<AppState>, query: String) -> Result<()> {
    state.history.searched(&state.library, &query)
}

/// Forgets one search, or all of them.
#[tauri::command]
pub fn searches_forget(state: State<AppState>, query: Option<String>) -> Result<()> {
    state.library.forget_search(query.as_deref())
}

#[tauri::command]
pub fn stats_save_card(app: tauri::AppHandle, png: Vec<u8>) -> Result<String> {
    crate::commands::save_card(&app, &png, "year")
}

#[tauri::command]
pub fn rules_list(state: State<AppState>) -> Result<Vec<RulePlaylist>> {
    state.library.rule_playlists()
}

#[tauri::command]
pub fn rules_get(state: State<AppState>, id: String) -> Result<RulePage> {
    state.library.rule_page(&id)
}

#[tauri::command]
pub fn rules_preview(state: State<AppState>, rules: Vec<Rule>) -> Result<Vec<Track>> {
    state.library.rules_preview(&rules)
}

#[tauri::command]
pub fn rules_save(
    state: State<AppState>,
    id: Option<String>,
    name: String,
    rules: Vec<Rule>,
) -> Result<String> {
    state
        .library
        .save_rule_playlist(id.as_deref(), &name, &rules)
}

#[tauri::command]
pub fn rules_delete(state: State<AppState>, id: String) -> Result<()> {
    state.library.delete_rule_playlist(&id)
}

fn filter(state: &AppState) -> Result<Filter> {
    Ok(Filter {
        blocks: state.library.blocks()?,
        skip_explicit: state.settings.get().skip_explicit,
    })
}

#[tauri::command]
pub fn smart_lists_list(state: State<AppState>) -> Result<SmartLists> {
    smart_lists::smart_lists(&state.library, &filter(&state)?, chrono::Local::now())
}

/// Top songs of the most played Artists that are new to the listener.
#[tauri::command]
pub async fn smart_lists_discovery(state: State<'_, AppState>) -> Result<Vec<Track>> {
    let filter = filter(&state)?;
    let discovery = smart_lists::discovery(&state.library, &filter)?;
    let mut pages = Vec::new();
    let mut failure = None;
    for artist in &discovery.artists {
        match state.catalog.artist(artist).await {
            Ok(page) => pages.push(page.top_songs),
            Err(e) => failure = Some(e),
        }
    }
    match failure {
        Some(e) if pages.is_empty() => Err(e),
        _ => Ok(discovery.pick(pages, &filter)),
    }
}

#[tauri::command]
pub fn smart_lists_save(
    state: State<AppState>,
    name: String,
    tracks: Vec<Track>,
) -> Result<Playlist> {
    state.library.save_as_playlist(&name, &tracks)
}

#[tauri::command]
pub fn analysis_get(state: State<AppState>, video_ids: Vec<String>) -> Result<Vec<TrackTone>> {
    state.library.tones(&video_ids)
}

/// The batch analysis under way, to stop it.
#[derive(Default)]
pub struct Analysing(std::sync::Mutex<Option<Cancel>>);

impl Analysing {
    fn replace(&self, next: Option<Cancel>) {
        let mut current = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(old) = std::mem::replace(&mut *current, next) {
            old.cancel();
        }
    }
}

#[derive(Clone, serde::Serialize)]
struct Progress {
    done: usize,
    total: usize,
}

/// Fetches and analyses, in the background, those not analysed yet. Progress comes on
/// the "analysis" event.
#[tauri::command]
pub fn analysis_run(
    app: tauri::AppHandle,
    analysing: State<Analysing>,
    video_ids: Vec<String>,
) -> Result<()> {
    let network = Arc::new(crate::engine::ipc::network(&app)?);
    let mut video_ids = video_ids;
    video_ids.retain(|id| crate::origin::is_youtube(id));
    let cancel = Cancel::default();
    analysing.replace(Some(cancel.clone()));
    std::thread::spawn(move || {
        crate::engine::job::give_way();
        let state = app.state::<AppState>();
        let url_of = |video: &str| {
            tauri::async_runtime::block_on(state.streams.resolve(video, false)).map(|s| s.url)
        };
        analysis::run(
            &state.library,
            &video_ids,
            network,
            url_of,
            &cancel,
            |done, total| {
                let _ = app.emit("analysis", Progress { done, total });
            },
        );
    });
    Ok(())
}

#[tauri::command]
pub fn analysis_stop(analysing: State<Analysing>) {
    analysing.replace(None);
}
