//! IPC for podcasts and audiobooks (`spoken/`).

use std::collections::HashMap;
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_opener::OpenerExt;

use crate::error::{AppError, Code, Result};
use crate::origin::is_spoken;
use crate::playback::Shows;
use crate::spoken::transcript::{self, Said};
use crate::spoken::{
    books, directory, feed, notes, web, Chapter, Found, Heard, Kind, Page, Part, Show,
};
use crate::AppState;

/// How often subscriptions are asked for new episodes.
const EVERY: Duration = Duration::from_secs(60 * 60);
/// After the start, when Kumo has more pressing things to do.
const AFTER_START: Duration = Duration::from_secs(20);

fn shown(state: &AppState, found: Vec<Found>) -> Vec<Found> {
    state
        .shown
        .add(found.iter().filter_map(|f| f.cover_url.as_ref()));
    found
}

#[tauri::command]
pub async fn spoken_search(app: AppHandle, query: String) -> Result<Vec<Found>> {
    let query = query.trim();
    if query.is_empty() {
        return Ok(Vec::new());
    }
    let answer = web::text(&app.state::<Shows>().web, &directory::address(query)).await?;
    Ok(shown(&app.state::<AppState>(), directory::parse(&answer)))
}

/// Audiobooks by the site's own numbers for genre and language; 0 is any.
#[tauri::command]
pub async fn spoken_books(
    app: AppHandle,
    query: String,
    genre: u32,
    language: u32,
    page: u32,
) -> Result<Vec<Found>> {
    let client = &app.state::<Shows>().web;
    let found = books::search(client, query.trim(), genre, language, page.max(1)).await?;
    Ok(shown(&app.state::<AppState>(), found))
}

async fn fetch(app: &AppHandle, kind: Kind, source: &str) -> Result<String> {
    let client = &app.state::<Shows>().web;
    let fetched = match kind {
        Kind::Podcast => feed::parse(&web::text(client, source).await?)?,
        Kind::Book => {
            let page = web::text(client, source).await?;
            let number = books::number(&page)
                .ok_or_else(|| AppError::new(Code::Parse, "This page is not of a book"))?;
            books::parse_book(&web::text(client, &books::book_address(number)).await?)?
        }
    };
    app.state::<AppState>()
        .library
        .keep_show(kind, source, &fetched)
}

/// Reads a feed or a book and gives the id its page is under.
#[tauri::command]
pub async fn spoken_open(app: AppHandle, kind: Kind, source: String) -> Result<String> {
    let bad = || AppError::new(Code::InvalidInput, "Not an address of a feed");
    let mut source = source.trim().to_string();
    // As podcast apps write them in links.
    for scheme in ["feed://", "itpc://", "podcast://"] {
        if let Some(rest) = source.strip_prefix(scheme) {
            source = format!("https://{rest}");
        }
    }
    let url = url::Url::parse(&source).map_err(|_| bad())?;
    let fits = match kind {
        Kind::Podcast => matches!(url.scheme(), "http" | "https"),
        Kind::Book => books::is_page(&source),
    };
    if !fits {
        return Err(bad());
    }
    fetch(&app, kind, url.as_str()).await
}

/// `refresh` asks the source again first; without a network what is kept is shown.
#[tauri::command]
pub async fn spoken_show(app: AppHandle, id: String, refresh: bool) -> Result<Page> {
    let page = app.state::<AppState>().library.show(&id)?;
    // A book does not change.
    if !refresh || page.show.kind == Kind::Book {
        return Ok(page);
    }
    fetch(&app, page.show.kind, &page.show.source).await?;
    app.state::<AppState>().library.show(&id)
}

#[tauri::command]
pub fn spoken_save(state: State<AppState>, id: String, saved: bool) -> Result<()> {
    state.library.save_show(&id, saved)
}

/// What the user follows, and what there is to go on with.
#[derive(Serialize)]
pub struct Shelf {
    shows: Vec<Show>,
    unfinished: Vec<Part>,
    /// New episodes; none for books.
    latest: Vec<Part>,
}

#[tauri::command]
pub fn spoken_shelf(state: State<AppState>, kind: Kind) -> Result<Shelf> {
    let library = &state.library;
    Ok(Shelf {
        shows: library.saved_shows(kind)?,
        unfinished: library.unfinished(kind)?,
        latest: match kind {
            Kind::Podcast => library.latest_episodes()?,
            Kind::Book => Vec::new(),
        },
    })
}

#[tauri::command]
pub fn spoken_heard(state: State<AppState>) -> Result<HashMap<String, Heard>> {
    state.library.heard_until()
}

#[tauri::command]
pub fn spoken_set_heard(
    state: State<AppState>,
    id: String,
    position_sec: f64,
    played: bool,
) -> Result<()> {
    if !is_spoken(&id) || !position_sec.is_finite() {
        return Err(AppError::new(Code::InvalidInput, "Not spoken words"));
    }
    state.library.set_heard(
        &id,
        Heard {
            position_sec,
            played,
        },
    )
}

/// Chapters and transcript, fetched once and then kept.
pub async fn texts(state: &AppState, id: &str) -> Result<(Vec<Chapter>, Vec<Said>)> {
    if let Some(kept) = state.library.episode_texts(id)? {
        return Ok(kept);
    }
    let part = state.library.stored_part(id)?;
    let client = web::client()?;
    let mut chapters = part.extras.chapters;
    if let (true, Some(address)) = (chapters.is_empty(), &part.extras.chapters_url) {
        chapters = transcript::chapters(&web::text(&client, address).await?);
    }
    if chapters.is_empty() {
        chapters = notes::chapters(&notes::lines(&part.notes));
    }
    let mut said = Vec::new();
    for (address, mime) in &part.extras.transcripts {
        said = transcript::parse(mime, &web::text(&client, address).await?);
        if !said.is_empty() {
            break;
        }
    }
    state.library.keep_episode_texts(id, &chapters, &said)?;
    Ok((chapters, said))
}

#[derive(Serialize)]
pub struct Details {
    #[serde(flatten)]
    part: Part,
    notes: Vec<notes::Line>,
    people: Vec<String>,
    chapters: Vec<Chapter>,
    transcript: Vec<Said>,
}

#[tauri::command]
pub async fn spoken_details(state: State<'_, AppState>, id: String) -> Result<Details> {
    let part = state.library.stored_part(&id)?;
    // The notes are here even when what they link to cannot be reached.
    let (chapters, transcript) = texts(&state, &id).await.unwrap_or_else(|e| {
        tracing::info!("no chapters or transcript: {e}");
        (part.extras.chapters.clone(), Vec::new())
    });
    Ok(Details {
        part: state.library.part(&id)?,
        notes: notes::lines(&part.notes),
        people: part.extras.people,
        chapters,
        transcript,
    })
}

/// Opens a web address in the user's browser.
#[tauri::command]
pub fn open_link(app: AppHandle, url: String) -> Result<()> {
    let address = url::Url::parse(&url)
        .ok()
        .filter(|u| matches!(u.scheme(), "http" | "https"))
        .ok_or_else(|| AppError::new(Code::InvalidInput, "Not a web address"))?;
    app.opener()
        .open_url(address.as_str(), None::<&str>)
        .map_err(|e| AppError::new(Code::Internal, e.to_string()))
}

/// Looks for new episodes for as long as Kumo runs.
pub async fn keep_up(app: AppHandle) {
    tokio::time::sleep(AFTER_START).await;
    let library = &app.state::<AppState>().library;
    if let Err(e) = library.drop_unsaved_shows() {
        tracing::warn!("podcasts: {e}");
    }
    loop {
        for show in library.saved_shows(Kind::Podcast).unwrap_or_default() {
            if let Err(e) = fetch(&app, Kind::Podcast, &show.source).await {
                tracing::info!("podcast not refreshed: {e}");
            }
        }
        let _ = app.emit("shows", ());
        tokio::time::sleep(EVERY).await;
    }
}
