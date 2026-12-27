//! IPC for podcasts and audiobooks (`spoken/`).

use std::collections::HashMap;
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_opener::OpenerExt;

use crate::error::{AppError, Code, Result};
use crate::origin::is_spoken;
use crate::playback::Shows;
use crate::region;
use crate::spoken::transcript::{self, Said};
use crate::spoken::{
    archive, books, captions, directory, feed, notes, web, Chapter, Found, Heard, Kind, Page, Part,
    Show, Texts,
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

/// The podcasts most listened to in a country; `NotFound` where Apple has no chart.
#[tauri::command]
pub async fn spoken_chart(app: AppHandle, country: String) -> Result<Vec<Found>> {
    if !region::is_code(&country) {
        return Err(AppError::new(Code::InvalidInput, "Not a country"));
    }
    let client = &app.state::<Shows>().web;
    let chart = web::text(client, &directory::chart_address(&country)).await?;
    let numbers = directory::parse_chart(&chart)?;
    if numbers.is_empty() {
        return Err(AppError::new(
            Code::NotFound,
            "Apple has no chart for this country",
        ));
    }
    let answer = web::text(client, &directory::lookup_address(&numbers)).await?;
    Ok(shown(
        &app.state::<AppState>(),
        directory::in_order(&numbers, &answer),
    ))
}

/// Audiobooks the most have listened to, or the newest, in a language by the site's number.
#[tauri::command]
pub async fn spoken_book_list(
    app: AppHandle,
    order: archive::Order,
    language: u32,
    page: u32,
) -> Result<Vec<Found>> {
    let address = archive::address(order, language, page.max(1))
        .ok_or_else(|| AppError::new(Code::InvalidInput, "Not a language"))?;
    let answer = web::text(&app.state::<Shows>().web, &address).await?;
    Ok(shown(&app.state::<AppState>(), archive::parse(&answer)?))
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
    let mut source = source.to_string();
    let fetched = match kind {
        Kind::Podcast => feed::parse(&web::text(client, &source).await?)?,
        Kind::Book => {
            let number = match books::number_in(&source) {
                Some(number) => number,
                None => books::number(&web::text(client, &source).await?)
                    .ok_or_else(|| AppError::new(Code::Parse, "This page is not of a book"))?,
            };
            let book = web::text(client, &books::book_address(number)).await?;
            // However it was found, it is one book, known by its page.
            source = books::page_of(&book).unwrap_or(source);
            books::parse_book(&book)?
        }
    };
    app.state::<AppState>()
        .library
        .keep_show(kind, &source, &fetched)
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

/// Chapters and transcript as the feed has them, fetched once and then kept.
async fn texts(state: &AppState, id: &str) -> Result<Texts> {
    let part = state.library.stored_part(id)?;
    if let Some(kept) = state.library.episode_texts(id)? {
        // A transcript can come later than its episode.
        if !kept.said.is_empty() || part.extras.transcripts.is_empty() {
            return Ok(kept);
        }
    }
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
    let texts = Texts {
        chapters,
        said,
        captions_of: None,
    };
    state.library.keep_episode_texts(id, &texts)?;
    Ok(texts)
}

/// Those, and for a podcast without a transcript the captions of the same episode on YouTube.
/// That it has none is not kept: they are often added days later.
pub async fn all_texts(state: &AppState, id: &str) -> Result<Texts> {
    let mut texts = texts(state, id).await?;
    if !texts.said.is_empty() || !Kind::Podcast.owns(id) {
        return Ok(texts);
    }
    let track = state.library.part(id)?.track;
    let wanted = captions::Wanted {
        title: &track.title,
        show: track.album.as_ref().map_or("", |show| &show.title),
        duration_sec: f64::from(track.duration_sec),
    };
    if let Some(found) = captions::find(&wanted).await? {
        texts.said = found.lines;
        texts.captions_of = Some(found.video_id);
        state.library.keep_episode_texts(id, &texts)?;
    }
    Ok(texts)
}

/// Apart from the details, which should not wait for a search.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Transcript {
    transcript: Vec<Said>,
    captions_of: Option<String>,
}

#[tauri::command]
pub async fn spoken_captions(state: State<'_, AppState>, id: String) -> Result<Transcript> {
    let texts = all_texts(&state, &id).await?;
    Ok(Transcript {
        transcript: texts.said,
        captions_of: texts.captions_of,
    })
}

#[derive(Serialize)]
pub struct Details {
    #[serde(flatten)]
    part: Part,
    notes: Vec<notes::Line>,
    people: Vec<String>,
    chapters: Vec<Chapter>,
    #[serde(flatten)]
    transcript: Transcript,
}

#[tauri::command]
pub async fn spoken_details(state: State<'_, AppState>, id: String) -> Result<Details> {
    let part = state.library.stored_part(&id)?;
    // The notes are here even when what they link to cannot be reached.
    let texts = texts(&state, &id).await.unwrap_or_else(|e| {
        tracing::info!("no chapters or transcript: {e}");
        let kept = state.library.episode_texts(&id).ok().flatten();
        kept.unwrap_or_else(|| Texts {
            chapters: part.extras.chapters.clone(),
            ..Texts::default()
        })
    });
    Ok(Details {
        part: state.library.part(&id)?,
        notes: notes::lines(&part.notes),
        people: part.extras.people,
        chapters: texts.chapters,
        transcript: Transcript {
            transcript: texts.said,
            captions_of: texts.captions_of,
        },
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
