//! A playlist from a file or a YouTube link, matched against the Catalog and shown to the
//! user before anything is saved. The work is kept in the database, so it can stop and
//! carry on, after a restart too.

use async_trait::async_trait;
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use unicode_normalization::UnicodeNormalization;

use crate::catalog::{CatalogService, CatalogSource, Filter};
use crate::error::{AppError, Code, Result};
use crate::library::{now, LibraryRepo, Playlist};
use crate::model::Track;
use crate::origin::is_youtube;
use crate::spotify::{Kind, List};

/// Schema step: a playlist being brought in.
pub const SCHEMA: &str = "
    CREATE TABLE imports (id TEXT PRIMARY KEY, name TEXT NOT NULL, created_at INTEGER NOT NULL);
    CREATE TABLE import_items (
        import_id TEXT NOT NULL REFERENCES imports(id) ON DELETE CASCADE,
        position INTEGER NOT NULL, item_json TEXT NOT NULL,
        PRIMARY KEY (import_id, position));";

const MAX_BYTES: usize = 5 * 1024 * 1024;
const MAX_ITEMS: usize = 5000;
/// How many of the Catalog's answers the user may pick from.
const CANDIDATES: usize = 5;
/// Seconds two lengths of one recording may differ by.
const CLOSE_SEC: u32 = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    #[default]
    Pending,
    Sure,
    Unsure,
    Missing,
}

/// Where an entry stands in one of the lists of an import.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Place {
    pub list: usize,
    pub at: usize,
}

/// One entry of the file, and what the Catalog has for it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Item {
    pub title: String,
    pub artists: Vec<String>,
    pub duration_sec: u32,
    /// Named by the file itself, from a YouTube link.
    pub video_id: Option<String>,
    pub status: Status,
    pub candidates: Vec<Track>,
    /// The candidate to save; none leaves the entry out.
    pub choice: Option<usize>,
    /// Only in an import of several lists.
    pub places: Vec<Place>,
    /// Spotify's address of it.
    pub uri: Option<String>,
    /// What Spotify shows with it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub album: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cover: Option<String>,
    #[serde(skip)]
    pub explicit: bool,
}

impl Item {
    pub(crate) fn found(track: Track) -> Self {
        Self {
            title: track.title.clone(),
            artists: track.artists.clone(),
            duration_sec: track.duration_sec,
            video_id: Some(track.video_id.clone()),
            status: Status::Sure,
            candidates: vec![track],
            choice: Some(0),
            places: Vec::new(),
            uri: None,
            ..Self::default()
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Job {
    pub id: String,
    pub name: String,
    /// Several only when a whole library comes in.
    pub lists: Vec<List>,
    pub items: Vec<Item>,
}

/// One entry after it was matched.
#[derive(Debug, Clone, Serialize)]
pub struct Step {
    pub index: usize,
    pub item: Item,
}

#[async_trait]
pub trait Songs: Send + Sync {
    async fn songs(&self, query: &str) -> Result<Vec<Track>>;
    async fn by_id(&self, video_id: &str) -> Result<Track>;
    /// Albums in the shape of a Track, with their own ids, to be matched and shown alike.
    async fn albums(&self, _query: &str) -> Result<Vec<Track>> {
        Ok(Vec::new())
    }
    /// Artists in the shape of a Track: the name is its title.
    async fn artists(&self, _query: &str) -> Result<Vec<Track>> {
        Ok(Vec::new())
    }
}

fn shaped(id: String, title: String, artists: Vec<String>, cover: Option<String>) -> Track {
    Track {
        video_id: id,
        title,
        artists,
        artist_id: None,
        album: None,
        duration_sec: 0,
        thumbnail_url: cover,
        explicit: false,
    }
}

#[async_trait]
impl<S: CatalogSource> Songs for CatalogService<S> {
    async fn songs(&self, query: &str) -> Result<Vec<Track>> {
        Ok(self.search(query, Some(Filter::Songs)).await?.songs)
    }

    async fn by_id(&self, video_id: &str) -> Result<Track> {
        self.track(video_id).await
    }

    async fn albums(&self, query: &str) -> Result<Vec<Track>> {
        let found = self.search(query, Some(Filter::Albums)).await?.albums;
        Ok(found
            .into_iter()
            .map(|a| shaped(a.browse_id, a.title, a.artists, a.thumbnail_url))
            .collect())
    }

    async fn artists(&self, query: &str) -> Result<Vec<Track>> {
        let found = self.search(query, Some(Filter::Artists)).await?.artists;
        Ok(found
            .into_iter()
            .map(|a| shaped(a.channel_id, a.name, Vec::new(), a.thumbnail_url))
            .collect())
    }
}

fn invalid(message: &str) -> AppError {
    AppError::new(Code::InvalidInput, message)
}

/// The video a YouTube or YouTube Music address plays.
pub(crate) fn video_in(address: &str) -> Option<String> {
    let url = url::Url::parse(address.trim()).ok()?;
    let host = url.host_str()?;
    let host = ["www.", "music.", "m."]
        .iter()
        .find_map(|p| host.strip_prefix(p))
        .unwrap_or(host);
    let id = match host {
        "youtu.be" => url.path_segments()?.next()?.to_string(),
        "youtube.com" => url.query_pairs().find(|(k, _)| k == "v")?.1.into_owned(),
        _ => return None,
    };
    (!id.is_empty()
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'))
    .then_some(id)
}

fn artists_of(value: &str) -> Vec<String> {
    value
        .split([';', ','])
        .map(str::trim)
        .filter(|a| !a.is_empty())
        .map(String::from)
        .collect()
}

/// `Artist - Title`, or just a title.
fn item_from_label(label: &str) -> Item {
    let (artist, title) = label.split_once(" - ").unwrap_or(("", label));
    Item {
        title: title.trim().to_string(),
        artists: artists_of(artist),
        ..Item::default()
    }
}

/// Rows of a comma-separated file; a quoted cell may hold commas, quotes and line breaks.
pub(crate) fn rows(text: &str) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut cell = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => {
                cell.push('"');
                chars.next();
            }
            '"' if quoted => quoted = false,
            '"' if cell.is_empty() => quoted = true,
            ',' if !quoted => row.push(std::mem::take(&mut cell)),
            '\n' if !quoted => {
                row.push(std::mem::take(&mut cell));
                rows.push(std::mem::take(&mut row));
            }
            '\r' if !quoted => {}
            c => cell.push(c),
        }
    }
    if !cell.is_empty() || !row.is_empty() {
        row.push(cell);
        rows.push(row);
    }
    rows.retain(|r| r.iter().any(|c| !c.trim().is_empty()));
    rows
}

/// Takes off the mark Kumo and others put before a cell that looks like a formula.
fn unguard(cell: &str) -> &str {
    match cell.strip_prefix('\'') {
        Some(rest) if rest.starts_with(['=', '+', '@', '\t', '\r']) => rest,
        _ => cell,
    }
}

/// `m:ss`, `h:mm:ss` or whole seconds.
fn seconds(value: &str) -> u32 {
    value
        .split(':')
        .try_fold(0_u32, |total, part| {
            part.trim()
                .parse::<u32>()
                .ok()
                .and_then(|n| total.checked_mul(60)?.checked_add(n))
        })
        .unwrap_or(0)
}

/// Exportify, TuneMyMusic, Soundiiz and Kumo's own export, told apart by their headings.
fn from_csv(text: &str) -> Result<Vec<Item>> {
    let rows = rows(text);
    let Some((head, body)) = rows.split_first() else {
        return Ok(Vec::new());
    };
    let head: Vec<String> = head.iter().map(|h| h.trim().to_lowercase()).collect();
    let column = |names: &[&str]| names.iter().find_map(|n| head.iter().position(|h| h == n));
    let title = column(&["track name", "title", "name", "song", "track"])
        .ok_or_else(|| invalid("No column of titles in this CSV file"))?;
    let artist = column(&["artist name(s)", "artist name", "artist", "artists"]);
    let millis = column(&["duration (ms)", "track duration (ms)"]);
    let length = column(&["duration", "length"]);
    let link = column(&["url", "track url"]);
    Ok(body
        .iter()
        .map(|row| {
            let get = |at: Option<usize>| {
                at.and_then(|i| row.get(i))
                    .map_or("", |c| unguard(c.trim()))
            };
            Item {
                title: get(Some(title)).to_string(),
                artists: artists_of(get(artist)),
                duration_sec: get(millis)
                    .parse::<u64>()
                    .map(|ms| (ms / 1000).min(u64::from(u32::MAX)) as u32)
                    .unwrap_or_else(|_| seconds(get(length))),
                video_id: video_in(get(link)),
                ..Item::default()
            }
        })
        .collect())
}

fn from_m3u(text: &str) -> Vec<Item> {
    let mut items = Vec::new();
    let mut heading: Option<Item> = None;
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        if let Some(info) = line.strip_prefix("#EXTINF:") {
            let (length, label) = info.split_once(',').unwrap_or((info, ""));
            let mut item = item_from_label(label);
            item.duration_sec = length
                .split_whitespace()
                .next()
                .and_then(|l| l.parse::<f64>().ok())
                .map_or(0, |l| l.max(0.0) as u32);
            heading = Some(item);
        } else if !line.starts_with('#') {
            let video_id = video_in(line);
            let item = heading.take().unwrap_or_else(|| {
                // Only a location: the file's name is all there is to search for.
                let name = line.rsplit(['/', '\\']).next().unwrap_or(line);
                let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
                item_from_label(if video_id.is_some() { "" } else { stem })
            });
            items.push(Item { video_id, ..item });
        }
    }
    items
}

fn from_xspf(text: &str) -> Result<(Option<String>, Vec<Item>)> {
    let document =
        roxmltree::Document::parse(text).map_err(|_| invalid("This XSPF file cannot be read"))?;
    let child = |node: roxmltree::Node, name: &str| {
        node.children()
            .find(|c| c.tag_name().name() == name)
            .and_then(|c| c.text())
            .map(|t| t.trim().to_string())
            .unwrap_or_default()
    };
    let name = child(document.root_element(), "title");
    let items = document
        .descendants()
        .filter(|n| n.tag_name().name() == "track")
        .map(|track| Item {
            title: child(track, "title"),
            artists: artists_of(&child(track, "creator")),
            duration_sec: child(track, "duration")
                .parse::<u64>()
                .map_or(0, |ms| (ms / 1000).min(u64::from(u32::MAX)) as u32),
            video_id: video_in(&child(track, "location")),
            ..Item::default()
        })
        .collect();
    Ok(((!name.is_empty()).then_some(name), items))
}

#[derive(Deserialize)]
struct Exported {
    name: Option<String>,
    tracks: Vec<Track>,
}

/// The playlist a file holds, under its own name where it has one, else the file's.
pub fn parse(file_name: &str, text: &str) -> Result<(String, Vec<Item>)> {
    if text.len() > MAX_BYTES {
        return Err(invalid("This file is too large"));
    }
    let text = text.trim_start_matches('\u{feff}');
    let (stem, extension) = file_name.rsplit_once('.').unwrap_or((file_name, ""));
    let (name, mut items) = match extension.to_lowercase().as_str() {
        "csv" => (None, from_csv(text)?),
        "m3u" | "m3u8" => (None, from_m3u(text)),
        "xspf" => from_xspf(text)?,
        "json" => {
            let exported: Exported = serde_json::from_str(text)
                .map_err(|_| invalid("This is not a playlist Kumo exported"))?;
            let tracks = exported.tracks.into_iter();
            (
                exported.name,
                // Only YouTube's mean the same on another computer.
                tracks
                    .filter(|t| is_youtube(&t.video_id))
                    .map(Item::found)
                    .collect(),
            )
        }
        _ => return Err(invalid("Kumo reads M3U, XSPF, CSV and JSON files")),
    };
    items.retain(|i| !i.title.is_empty() || i.video_id.is_some());
    if items.is_empty() {
        return Err(invalid("No Tracks found in this file"));
    }
    if items.len() > MAX_ITEMS {
        return Err(invalid("This file has too many Tracks"));
    }
    Ok((name.unwrap_or_else(|| stem.to_string()), items))
}

/// A title or a name as compared: no bracketed notes, no punctuation, one case.
pub(crate) fn plain(value: &str) -> String {
    let mut depth = 0_u32;
    let mut out = String::new();
    let lower = value.to_lowercase();
    let lower = lower.split(" - remaster").next().unwrap_or_default();
    for c in lower.chars() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.saturating_sub(1),
            c if depth == 0 => out.push(if c.is_alphanumeric() { c } else { ' ' }),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Words that make it another recording of the song.
const VERSIONS: [&str; 14] = [
    "live",
    "remix",
    "mix",
    "edit",
    "acoustic",
    "instrumental",
    "karaoke",
    "cover",
    "demo",
    "sped",
    "slowed",
    "reverb",
    "extended",
    "session",
];

pub(crate) fn is_version(word: &str) -> bool {
    VERSIONS.contains(&word)
}

fn words(value: &str) -> impl Iterator<Item = String> + '_ {
    value
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
}

/// Without accents: catalogs do not agree on them ("Şımarık", "Simarik").
pub(crate) fn bare(value: &str) -> String {
    value
        .nfd()
        .filter(|c| !('\u{300}'..='\u{36f}').contains(c))
        .map(|c| match c {
            'ı' => 'i',
            'đ' => 'd',
            'ł' => 'l',
            'ø' => 'o',
            c => c,
        })
        .collect()
}

/// The title without what only names the version, and the words that name it: in brackets,
/// or after a dash as Spotify writes them ("Song - Radio Edit").
fn versioned(title: &str) -> (String, Vec<String>) {
    let (title, note) = match title.rsplit_once(" - ") {
        Some((song, note)) if words(note).any(|w| is_version(&w)) => (song, note),
        _ => (title, ""),
    };
    let mut notes = note.to_string();
    let mut depth = 0_u32;
    for c in title.chars() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.saturating_sub(1),
            c if depth > 0 => {
                notes.push(c);
                continue;
            }
            _ => {}
        }
        notes.push(' ');
    }
    let mut version: Vec<String> = words(&notes).filter(|w| is_version(w)).collect();
    version.sort();
    version.dedup();
    (plain(title), version)
}

/// How well `track` answers `item`: whether it is surely it, or at least plausibly, and a
/// score to sort by.
pub(crate) fn judge(item: &Item, track: &Track) -> (bool, bool, u32) {
    let ((wanted, wanted_version), (found, version)) =
        (versioned(&item.title), versioned(&track.title));
    let same_version = wanted_version == version;
    let spelled = wanted == found;
    let (wanted, found) = (bare(&wanted), bare(&found));
    let title = match () {
        _ if wanted.is_empty() => 0,
        _ if wanted == found => 2,
        _ if !found.is_empty() && (wanted.contains(&found) || found.contains(&wanted)) => 1,
        _ => 0,
    };
    let artist = item.artists.iter().map(|a| bare(&plain(a))).any(|a| {
        !a.is_empty()
            && track
                .artists
                .iter()
                .map(|b| bare(&plain(b)))
                .any(|b| !b.is_empty() && (a.contains(&b) || b.contains(&a)))
    });
    let known = item.duration_sec > 0 && track.duration_sec > 0;
    let close = known && item.duration_sec.abs_diff(track.duration_sec) <= CLOSE_SEC;
    // Where the lengths cannot tell, the names have to.
    let sure = title == 2 && artist && (close || (!known && same_version));
    let plausible = title > 0 && (artist || close || item.artists.is_empty());
    let score = title * 8
        + u32::from(artist) * 6
        + u32::from(close) * 4
        + u32::from(same_version) * 2
        + u32::from(spelled);
    (sure, plausible, score)
}

/// Fills in what the Catalog has for one entry. A network failure leaves it pending.
pub async fn settle(songs: &dyn Songs, item: &mut Item) -> Result<()> {
    if let Some(id) = &item.video_id {
        match songs.by_id(id).await {
            Ok(track) => {
                *item = Item {
                    video_id: item.video_id.clone(),
                    ..Item::found(track)
                };
                return Ok(());
            }
            Err(e) if e.code == Code::Network => return Err(e),
            // The video is gone; its title may still find the song.
            Err(_) => {}
        }
    }
    let query = format!("{} {}", item.title, item.artists.join(" "));
    let found = if item.title.is_empty() {
        Vec::new()
    } else {
        songs.songs(query.trim()).await?
    };
    pick(item, found);
    Ok(())
}

/// The same for an Album or an Artist.
pub(crate) async fn settle_named(songs: &dyn Songs, item: &mut Item, kind: Kind) -> Result<()> {
    let query = format!("{} {}", item.title, item.artists.join(" "));
    let found = match kind {
        Kind::Albums => songs.albums(query.trim()).await?,
        _ => songs.artists(query.trim()).await?,
    };
    pick(item, found);
    // An Artist is known by the name alone.
    if kind == Kind::Artists {
        let same = |t: &Track| plain(&t.title) == plain(&item.title);
        if item.candidates.first().is_some_and(same) {
            item.status = Status::Sure;
        }
    }
    Ok(())
}

fn pick(item: &mut Item, found: Vec<Track>) {
    let mut judged: Vec<_> = found.into_iter().map(|t| (judge(item, &t), t)).collect();
    // Stable, so the Catalog's own order settles a tie.
    judged.sort_by_key(|((_, _, score), _)| std::cmp::Reverse(*score));
    let best = judged.first().map(|(j, _)| (j.0, j.1));
    item.status = match best {
        Some((true, _)) => Status::Sure,
        Some((_, true)) => Status::Unsure,
        _ => Status::Missing,
    };
    item.choice = matches!(item.status, Status::Sure | Status::Unsure).then_some(0);
    item.candidates = judged
        .into_iter()
        .take(CANDIDATES)
        .map(|(_, t)| t)
        .collect();
}

fn stored(item: &Item) -> Result<String> {
    serde_json::to_string(item).map_err(|e| AppError::new(Code::Internal, e.to_string()))
}

fn loaded(json: &str) -> Result<Item> {
    serde_json::from_str(json).map_err(|e| AppError::new(Code::Parse, e.to_string()))
}

impl LibraryRepo {
    /// Starts over: one import is worked on at a time.
    pub fn start_import(&self, name: &str, items: Vec<Item>) -> Result<Job> {
        self.start_lists(name, Vec::new(), items)
    }

    pub fn start_lists(&self, name: &str, lists: Vec<List>, items: Vec<Item>) -> Result<Job> {
        let lists_json = serde_json::to_string(&lists)
            .map_err(|e| AppError::new(Code::Internal, e.to_string()))?;
        let mut db = self.db();
        let tx = db.transaction()?;
        tx.execute("DELETE FROM imports", [])?;
        let id: String = tx.query_row("SELECT lower(hex(randomblob(16)))", [], |r| r.get(0))?;
        tx.execute(
            "INSERT INTO imports (id, name, created_at, lists_json) VALUES (?1, ?2, ?3, ?4)",
            params![id, name, now(), lists_json],
        )?;
        for (position, item) in items.iter().enumerate() {
            tx.execute(
                "INSERT INTO import_items VALUES (?1, ?2, ?3)",
                params![id, position as i64, stored(item)?],
            )?;
        }
        tx.commit()?;
        Ok(Job {
            id,
            name: name.to_string(),
            lists,
            items,
        })
    }

    pub fn current_import(&self) -> Result<Option<Job>> {
        let db = self.db();
        let Some((id, name, lists)) = db
            .query_row("SELECT id, name, lists_json FROM imports", [], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                ))
            })
            .optional()?
        else {
            return Ok(None);
        };
        let mut statement = db
            .prepare("SELECT item_json FROM import_items WHERE import_id = ?1 ORDER BY position")?;
        let items = statement
            .query_map([&id], |r| r.get::<_, String>(0))?
            .map(|json| loaded(&json?))
            .collect::<Result<_>>()?;
        let lists =
            serde_json::from_str(&lists).map_err(|e| AppError::new(Code::Parse, e.to_string()))?;
        Ok(Some(Job {
            id,
            name,
            lists,
            items,
        }))
    }

    fn import_item(&self, id: &str, index: usize) -> Result<Item> {
        let json: Option<String> = self
            .db()
            .query_row(
                "SELECT item_json FROM import_items WHERE import_id = ?1 AND position = ?2",
                params![id, index as i64],
                |r| r.get(0),
            )
            .optional()?;
        loaded(&json.ok_or_else(|| AppError::new(Code::NotFound, "No such import"))?)
    }

    fn keep_import_item(&self, id: &str, index: usize, item: &Item) -> Result<()> {
        self.db().execute(
            "UPDATE import_items SET item_json = ?3 WHERE import_id = ?1 AND position = ?2",
            params![id, index as i64, stored(item)?],
        )?;
        Ok(())
    }

    pub fn choose_import(&self, id: &str, index: usize, choice: Option<usize>) -> Result<()> {
        let mut item = self.import_item(id, index)?;
        if choice.is_some_and(|c| c >= item.candidates.len()) {
            return Err(invalid("No such candidate"));
        }
        item.choice = choice;
        self.keep_import_item(id, index, &item)
    }

    /// Saves the chosen Tracks as a Library playlist and forgets the import.
    pub fn save_import(&self, id: &str, name: &str) -> Result<Playlist> {
        let job = self
            .current_import()?
            .filter(|job| job.id == id)
            .ok_or_else(|| AppError::new(Code::NotFound, "No such import"))?;
        let tracks: Vec<Track> = job
            .items
            .into_iter()
            .filter_map(|item| item.candidates.into_iter().nth(item.choice?))
            .collect();
        if tracks.is_empty() {
            return Err(invalid("Nothing chosen to save"));
        }
        let playlist = self.save_as_playlist(name, &tracks)?;
        self.discard_import()?;
        Ok(playlist)
    }

    pub fn discard_import(&self) -> Result<()> {
        self.db().execute("DELETE FROM imports", [])?;
        Ok(())
    }
}

/// Matches the next entry still waiting; `None` once all are done.
pub async fn step(library: &LibraryRepo, songs: &dyn Songs, id: &str) -> Result<Option<Step>> {
    let Some((index, mut item, kind)) = library.waiting_import(id)? else {
        return Ok(None);
    };
    match kind {
        Some(kind @ (Kind::Albums | Kind::Artists)) => settle_named(songs, &mut item, kind).await?,
        _ => settle(songs, &mut item).await?,
    }
    library.keep_import_item(id, index, &item)?;
    Ok(Some(Step { index, item }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::tests::{repo, track};

    fn wanted(title: &str, artist: &str, duration_sec: u32) -> Item {
        Item {
            title: title.into(),
            artists: artists_of(artist),
            duration_sec,
            ..Item::default()
        }
    }

    fn song(id: &str, title: &str, artist: &str, duration_sec: u32) -> Track {
        Track {
            title: title.into(),
            duration_sec,
            ..track(id, artist)
        }
    }

    /// Answers every search with the same songs, or is offline.
    struct Fake(Result<Vec<Track>>);

    #[async_trait]
    impl Songs for Fake {
        async fn songs(&self, _: &str) -> Result<Vec<Track>> {
            match &self.0 {
                Ok(tracks) => Ok(tracks.clone()),
                Err(e) => Err(AppError::new(e.code, e.message.clone())),
            }
        }

        async fn by_id(&self, id: &str) -> Result<Track> {
            match &self.0 {
                Ok(tracks) => tracks
                    .iter()
                    .find(|t| t.video_id == id)
                    .cloned()
                    .ok_or_else(|| AppError::new(Code::NotFound, "gone")),
                Err(e) => Err(AppError::new(e.code, e.message.clone())),
            }
        }
    }

    #[test]
    fn exportify_tunemymusic_and_our_own_csv_are_read() {
        let (name, items) = parse(
            "Đi đường.csv",
            "\u{feff}\"Track Name\",\"Artist Name(s)\",\"Album Name\",\"Duration (ms)\",\"URL\"\r\n\
             \"'=Một, \"\"hai\"\"\",\"A, B\",\"x\",\"90500\",\"https://music.youtube.com/watch?v=abc_1\"\r\n",
        )
        .unwrap();
        assert_eq!(name, "Đi đường");
        assert_eq!(
            items,
            [Item {
                video_id: Some("abc_1".into()),
                ..wanted("=Một, \"hai\"", "A;B", 90)
            }]
        );
        let (_, items) = parse(
            "t.csv",
            "Track name,Artist name,Album,Duration\nSong,Ai,Al,3:05\n",
        )
        .unwrap();
        assert_eq!(items, [wanted("Song", "Ai", 185)]);
        assert!(parse("t.csv", "a,b\n1,2\n").is_err());
    }

    #[test]
    fn m3u_and_xspf_are_read() {
        let (_, items) = parse(
            "l.m3u8",
            "#EXTM3U\n#EXTINF:200,Ai Đó - Bài Một\nhttps://youtu.be/xyz\nC:\\Nhac\\B - Hai.mp3\n",
        )
        .unwrap();
        assert_eq!(
            items,
            [
                Item {
                    video_id: Some("xyz".into()),
                    ..wanted("Bài Một", "Ai Đó", 200)
                },
                wanted("Hai", "B", 0),
            ]
        );
        let (name, items) = parse(
            "f.xspf",
            "<playlist xmlns=\"http://xspf.org/ns/0/\"><title>Tối</title><trackList><track>\
             <title>T &amp; U</title><creator>C</creator><duration>61000</duration></track></trackList></playlist>",
        )
        .unwrap();
        assert_eq!(
            (name.as_str(), items),
            ("Tối", vec![wanted("T & U", "C", 61)])
        );
        assert!(parse("x.exe", "").is_err());
        assert!(parse("x.m3u", "#EXTM3U\n").is_err());
    }

    #[tokio::test]
    async fn entries_fall_into_sure_unsure_and_missing() {
        let found = Fake(Ok(vec![
            song("cover", "Hello", "Someone Else", 300),
            song("real", "Hello (Official Audio)", "Adele", 296),
        ]));
        let mut item = wanted("Hello", "Adele", 295);
        settle(&found, &mut item).await.unwrap();
        assert_eq!((item.status, item.choice), (Status::Sure, Some(0)));
        assert_eq!(item.candidates[0].video_id, "real");

        // The right words by the right Artist, but another length.
        let mut item = wanted("Hello", "Adele", 200);
        settle(&found, &mut item).await.unwrap();
        assert_eq!(item.status, Status::Unsure);

        // Without a length, the plain song goes before its versions, and one is no other.
        let found = Fake(Ok(vec![
            song("edit", "Hello (Radio Edit)", "Adele", 200),
            song("real", "Hello", "Adele", 296),
        ]));
        for (title, id) in [("Hello", "real"), ("Hello - Radio Edit", "edit")] {
            let mut item = wanted(title, "Adele", 0);
            settle(&found, &mut item).await.unwrap();
            assert_eq!(item.status, Status::Sure);
            assert_eq!(item.candidates[0].video_id, id);
        }
        // Accents may be missing, but the one spelled the same goes first.
        let spelled = Fake(Ok(vec![
            song("other", "Simarik", "Tarkan", 0),
            song("same", "Şımarık", "Tarkan", 0),
        ]));
        let mut item = wanted("Şımarık", "Tarkan", 0);
        settle(&spelled, &mut item).await.unwrap();
        assert_eq!(item.status, Status::Sure);
        assert_eq!(item.candidates[0].video_id, "same");
        assert!(judge(&item, &item.candidates[1]).0);

        let mut item = wanted("Hello - Live", "Adele", 0);
        settle(&found, &mut item).await.unwrap();
        assert_eq!(item.status, Status::Unsure);

        let mut item = wanted("Another song", "Nobody", 100);
        settle(&found, &mut item).await.unwrap();
        assert_eq!((item.status, item.choice), (Status::Missing, None));
        assert_eq!(item.candidates.len(), 2, "still there to pick from");
    }

    #[tokio::test]
    async fn work_stops_and_carries_on_and_saves_only_what_was_chosen() {
        let (_dir, library) = repo();
        let job = library
            .start_import(
                "In",
                vec![
                    wanted("a", "A", 0),
                    wanted("b", "B", 0),
                    wanted("c", "C", 0),
                ],
            )
            .unwrap();
        let found = Fake(Ok(vec![song("a", "a", "A", 10), song("b", "b", "B", 10)]));
        assert_eq!(
            step(&library, &found, &job.id)
                .await
                .unwrap()
                .unwrap()
                .index,
            0
        );

        let offline = Fake(Err(AppError::new(Code::Network, "offline")));
        assert!(step(&library, &offline, &job.id).await.is_err());
        let kept = library.current_import().unwrap().unwrap();
        assert_eq!(
            kept.items.iter().map(|i| i.status).collect::<Vec<_>>(),
            [Status::Sure, Status::Pending, Status::Pending]
        );

        while step(&library, &found, &job.id).await.unwrap().is_some() {}
        assert!(library.choose_import(&job.id, 0, Some(9)).is_err());
        library.choose_import(&job.id, 0, None).unwrap();
        let playlist = library.save_import(&job.id, "In").unwrap();
        let saved = library.playlist(&playlist.id).unwrap().tracks;
        assert_eq!(
            saved
                .iter()
                .map(|t| t.video_id.as_str())
                .collect::<Vec<_>>(),
            ["b"]
        );
        assert!(library.current_import().unwrap().is_none());
    }
}
