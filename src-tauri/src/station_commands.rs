//! IPC for Stations (`stations.rs`).

use tauri::{AppHandle, Manager, State};

use crate::error::Result;
use crate::playback::Shows;
use crate::stations::{self, Country, Station};
use crate::AppState;

#[tauri::command]
pub async fn station_search(
    app: AppHandle,
    name: String,
    tag: String,
    country: String,
    page: u32,
) -> Result<Vec<Station>> {
    let client = &app.state::<Shows>().web;
    let found = stations::search(client, name.trim(), tag.trim(), &country, page).await?;
    app.state::<AppState>()
        .shown
        .add(found.iter().filter_map(|s| s.cover_url.as_ref()));
    Ok(found)
}

#[tauri::command]
pub async fn station_countries(app: AppHandle) -> Result<Vec<Country>> {
    stations::countries(&app.state::<Shows>().web).await
}

#[tauri::command]
pub fn station_favourites(state: State<AppState>) -> Result<Vec<Station>> {
    state.library.stations()
}

#[tauri::command]
pub fn station_save(state: State<AppState>, station: Station, saved: bool) -> Result<()> {
    state.library.save_station(&station, saved)
}

/// The song the Station playing now says is on the air.
#[tauri::command]
pub async fn station_on_air(app: AppHandle, id: String) -> Result<Option<String>> {
    let shows = app.state::<Shows>();
    match shows.tuned.url(&id) {
        Some(url) => stations::on_air(&shows.web, &url).await,
        None => Ok(None),
    }
}
