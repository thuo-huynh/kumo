//! IPC for Stations (`stations.rs`).

use tauri::ipc::{Channel, Response};
use tauri::{AppHandle, Manager, State};

use crate::error::Result;
use crate::on_air;
use crate::playback::Shows;
use crate::stations::{self, Country, Station};
use crate::AppState;

#[tauri::command]
pub async fn station_search(
    app: AppHandle,
    name: String,
    tag: String,
    country: String,
    order: stations::Order,
    page: u32,
) -> Result<Vec<Station>> {
    let client = &app.state::<Shows>().web;
    let found = stations::search(client, name.trim(), tag.trim(), &country, order, page).await?;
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

/// Sends the sound of the Station tuned in to, and an empty piece when it stays away. The
/// answer is its type, or nothing where the WebView has to open the address itself.
#[tauri::command]
pub async fn station_listen(
    app: AppHandle,
    pieces: Channel<Response>,
) -> Result<Option<&'static str>> {
    let shows = app.state::<Shows>();
    let mine = shows.tuned.listen();
    let Some(url) = shows.tuned.last() else {
        return Ok(None);
    };
    let web = shows.web.clone();
    let response = on_air::open(&web, &url).await?;
    let Some(mime) = on_air::mime(&response) else {
        return Ok(None);
    };
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let wanted = || app.state::<Shows>().tuned.is_listening(mine);
        on_air::relay(&web, &url, Some(response), |piece| {
            wanted() && pieces.send(Response::new(piece)).is_ok()
        })
        .await;
        if wanted() {
            let _ = pieces.send(Response::new(Vec::new()));
        }
    });
    Ok(Some(mime))
}

/// Nobody listens any more.
#[tauri::command]
pub fn station_leave(app: AppHandle) {
    app.state::<Shows>().tuned.listen();
}
