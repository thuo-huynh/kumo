use tauri::State;

use super::source::{Category, Seed, Suggestions};
use super::Listener;
use crate::error::Result;
use crate::model::Track;
use crate::AppState;

fn listener(state: &AppState) -> Result<Listener> {
    Listener::load(
        &state.library,
        state.settings.get().skip_explicit,
        chrono::Local::now(),
    )
}

#[tauri::command]
pub async fn radio_for(
    state: State<'_, AppState>,
    seed: Seed,
    exclude: Vec<String>,
) -> Result<Vec<Track>> {
    let listener = listener(&state)?;
    super::radio(state.catalog.source(), &seed, &listener, &exclude).await
}

#[tauri::command]
pub async fn radio_build(
    state: State<'_, AppState>,
    seeds: Vec<Seed>,
    percent_new: u8,
) -> Result<Vec<Track>> {
    let listener = listener(&state)?;
    super::build(state.catalog.source(), &seeds, percent_new, &listener).await
}

#[tauri::command]
pub async fn radio_enhance(
    state: State<'_, AppState>,
    tracks: Vec<Track>,
    count: usize,
) -> Result<Vec<Track>> {
    let listener = listener(&state)?;
    super::enhance(state.catalog.source(), &tracks, count, &listener).await
}

#[tauri::command]
pub async fn radio_categories(state: State<'_, AppState>) -> Result<Vec<Category>> {
    state.catalog.source().categories().await
}

/// Forgets the learned taste; the Listening history stays.
#[tauri::command]
pub fn taste_reset(state: State<AppState>) -> Result<()> {
    state.library.reset_taste()
}
