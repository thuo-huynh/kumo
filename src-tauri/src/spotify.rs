//! A whole Library out of the "Account data" that Spotify sends on request
//! (`my_spotify_data.zip`): liked songs, playlists, albums and Artists. It becomes one import
//! (`import.rs`) of several lists. The layout of the files was learned from ShadeTube
//! (`SpotifyExport.cpp`). `account` reads the same out of the account itself.

pub mod account;
pub mod commands;
mod home;
mod live;
mod sync;
pub use sync::{find, COVERS, SCHEMA as SYNC, SEEN};
mod totp;

use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::path::PathBuf;

use percent_encoding::percent_decode_str;
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::{AppError, Code, Result};
use crate::import::{Item, Place, Status};
use crate::library::{append, artists_json, now, save_track, LibraryRepo, LIKED_ID};
use crate::model::Track;
use crate::past::content;

/// Schema step: an import of several lists.
pub const SCHEMA: &str = "ALTER TABLE imports ADD COLUMN lists_json TEXT NOT NULL DEFAULT '[]';";

/// Schema step: what an address of Spotify's was matched with, so syncing again asks the
/// Catalog only about what is new.
pub const MATCHES: &str =
    "CREATE TABLE spotify_matches (uri TEXT PRIMARY KEY, track_json TEXT NOT NULL);";

/// Matching takes about half a second for each.
const MAX_ITEMS: usize = 20_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Liked,
    Playlist,
    Albums,
    Artists,
}

/// Where a part of the entries goes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct List {
    pub kind: Kind,
    /// Of a playlist.
    pub name: String,
    /// The user wants it.
    pub on: bool,
}

/// What came to the Library that was not there before.
#[derive(Debug, Default, PartialEq, Serialize)]
pub struct Saved {
    pub tracks: usize,
    pub playlists: usize,
    pub albums: usize,
    pub artists: usize,
}

/// Pictures come from Spotify's own hosts only.
pub fn is_cover(url: &str) -> bool {
    let url = url::Url::parse(url).ok().filter(|u| u.scheme() == "https");
    let host = url.as_ref().and_then(|u| u.host_str()).unwrap_or_default();
    [".scdn.co", ".spotifycdn.com"]
        .iter()
        .any(|suffix| host.ends_with(suffix))
}

fn invalid(message: &str) -> AppError {
    AppError::new(Code::InvalidInput, message)
}

fn text(value: &Value, key: &str) -> String {
    value[key].as_str().unwrap_or_default().trim().to_string()
}

fn entry(title: String, artist: String) -> Option<Item> {
    (!title.is_empty()).then(|| Item {
        title,
        // One name, commas and all: "Tyler, The Creator".
        artists: Some(artist).filter(|a| !a.is_empty()).into_iter().collect(),
        ..Item::default()
    })
}

/// A file of the user's own: `spotify:local:<artist>:<album>:<title>:<seconds>`.
fn local(uri: &str) -> Option<Item> {
    let mut parts = uri.strip_prefix("spotify:local:")?.split(':').map(|part| {
        percent_decode_str(&part.replace('+', " "))
            .decode_utf8_lossy()
            .trim()
            .to_string()
    });
    let (artist, _album, title) = (parts.next()?, parts.next()?, parts.next()?);
    let duration_sec = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    Some(Item {
        duration_sec,
        ..entry(title, artist)?
    })
}

/// Collects the lists; what is in several of them is matched once.
#[derive(Default)]
struct Export {
    lists: Vec<List>,
    items: Vec<Item>,
    seen: HashMap<String, usize>,
    /// The documents of Spotify's that were read.
    documents: usize,
}

impl Export {
    /// `entries` come with the address that tells one from another.
    fn add(&mut self, kind: Kind, name: String, entries: Vec<(String, Item)>) {
        if entries.is_empty() {
            return;
        }
        let list = self.lists.len();
        self.lists.push(List {
            kind,
            name,
            on: true,
        });
        for (at, (uri, mut item)) in entries.into_iter().enumerate() {
            let index = *self.seen.entry(uri.clone()).or_insert_with(|| {
                item.uri = Some(uri).filter(|uri| uri.starts_with("spotify:"));
                self.items.push(item);
                self.items.len() - 1
            });
            self.items[index].places.push(Place { list, at });
        }
    }

    fn check(&self) -> Result<()> {
        if self.items.is_empty() {
            return Err(invalid("This Spotify library is empty"));
        }
        if self.items.len() > MAX_ITEMS {
            return Err(invalid("This Spotify library is too large"));
        }
        Ok(())
    }

    fn read(&mut self, name: &str, json: &str) -> Result<()> {
        let name = name.rsplit(['/', '\\']).next().unwrap_or(name);
        let name = name.to_lowercase();
        let is_library = name == "yourlibrary.json";
        let is_playlists = name
            .strip_prefix("playlist")
            .and_then(|n| n.strip_suffix(".json"))
            .is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()));
        if !is_library && !is_playlists {
            return Ok(());
        }
        let broken = || invalid(&format!("{name} is not as Spotify writes it"));
        let json: Value =
            serde_json::from_str(json.trim_start_matches('\u{feff}')).map_err(|_| broken())?;
        if is_library {
            self.library(&json).ok_or_else(broken)?;
        } else {
            self.playlists(&json).ok_or_else(broken)?;
        }
        self.documents += 1;
        Ok(())
    }

    fn library(&mut self, json: &Value) -> Option<()> {
        let parts = [
            (Kind::Liked, "tracks", "track", "artist"),
            (Kind::Albums, "albums", "album", "artist"),
            (Kind::Artists, "artists", "name", ""),
        ];
        if !parts.iter().any(|(_, list, ..)| json[*list].is_array()) {
            return None;
        }
        for (kind, list, title, artist) in parts {
            let entries = json[list].as_array().into_iter().flatten();
            let entries = entries
                .filter_map(|e| Some((address(e, "uri"), entry(text(e, title), text(e, artist))?)))
                .collect();
            self.add(kind, String::new(), entries);
        }
        Some(())
    }

    fn playlists(&mut self, json: &Value) -> Option<()> {
        for playlist in json["playlists"].as_array()? {
            let entries = playlist["items"].as_array().into_iter().flatten();
            let entries = entries
                .filter_map(|e| {
                    // Episodes and audiobooks are not music.
                    let (track, file) = (&e["track"], &e["localTrack"]);
                    if track.is_object() {
                        let item = entry(text(track, "trackName"), text(track, "artistName"))?;
                        return Some((address(track, "trackUri"), item));
                    }
                    Some((address(file, "uri"), local(&text(file, "uri"))?))
                })
                .collect();
            let name = Some(text(playlist, "name")).filter(|n| !n.is_empty());
            let name = name.unwrap_or_else(|| "Spotify".into());
            self.add(Kind::Playlist, name, entries);
        }
        Some(())
    }
}

/// Without one, what the entry says tells it from the others.
fn address(entry: &Value, key: &str) -> String {
    Some(text(entry, key))
        .filter(|uri| !uri.is_empty())
        .unwrap_or_else(|| entry.to_string())
}

/// The lists in the zip Spotify sends, or in files taken out of it.
pub fn read(files: &[PathBuf]) -> Result<(Vec<List>, Vec<Item>)> {
    let mut export = Export::default();
    for path in files {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let file = File::open(path)?;
        if !name.to_lowercase().ends_with(".zip") {
            export.read(&name, &content(file, &name)?)?;
            continue;
        }
        let broken = |_| invalid("This zip cannot be read");
        let mut zip = zip::ZipArchive::new(file).map_err(broken)?;
        for index in 0..zip.len() {
            let entry = zip.by_index(index).map_err(broken)?;
            let name = entry.name().map_err(broken)?.into_owned();
            if name.to_lowercase().ends_with(".json") {
                export.read(&name, &content(entry, &name)?)?;
            }
        }
    }
    if export.documents == 0 {
        return Err(invalid("No YourLibrary.json or Playlist1.json in it"));
    }
    export.check()?;
    Ok((export.lists, export.items))
}

impl LibraryRepo {
    /// Which lists of the import are wanted.
    pub fn choose_lists(&self, id: &str, on: &[bool]) -> Result<()> {
        let job = self.import_named(id)?;
        if on.len() != job.lists.len() {
            return Err(invalid("Not the lists of this import"));
        }
        let mut lists = job.lists;
        for (list, on) in lists.iter_mut().zip(on) {
            list.on = *on;
        }
        let json = serde_json::to_string(&lists)
            .map_err(|e| AppError::new(Code::Internal, e.to_string()))?;
        self.db().execute(
            "UPDATE imports SET lists_json = ?2 WHERE id = ?1",
            params![id, json],
        )?;
        Ok(())
    }

    /// Fills in what earlier imports from Spotify settled.
    pub fn recall_matches(&self, items: &mut [Item]) -> Result<()> {
        let db = self.db();
        let mut known = db.prepare("SELECT track_json FROM spotify_matches WHERE uri = ?1")?;
        for item in items {
            let Some(uri) = &item.uri else { continue };
            let json: Option<String> = known.query_row([uri], |r| r.get(0)).optional()?;
            if let Some(track) = json.and_then(|json| serde_json::from_str(&json).ok()) {
                item.candidates = vec![track];
                item.choice = Some(0);
                item.status = Status::Sure;
            }
        }
        Ok(())
    }

    /// Adds what was matched to the Library and forgets the import. A playlist that is there
    /// by the same name gets only what it lacks, so a second time adds nothing twice.
    pub fn save_lists(&self, id: &str) -> Result<Saved> {
        let job = self.import_named(id)?;
        let mut chosen: Vec<Vec<(usize, &Track)>> = vec![Vec::new(); job.lists.len()];
        let mut matched = Vec::new();
        for item in &job.items {
            let Some(track) = item.choice.and_then(|c| item.candidates.get(c)) else {
                continue;
            };
            let wanted = |p: &Place| job.lists.get(p.list).is_some_and(|l| l.on);
            if let Some(uri) = item.uri.as_ref().filter(|_| item.places.iter().any(wanted)) {
                let json = serde_json::to_string(track)
                    .map_err(|e| AppError::new(Code::Internal, e.to_string()))?;
                matched.push((uri, json));
            }
            for place in &item.places {
                if let Some(list) = chosen.get_mut(place.list) {
                    list.push((place.at, track));
                }
            }
        }
        let mut saved = Saved::default();
        let mut used = HashSet::new();
        let mut db = self.db();
        let tx = db.transaction()?;
        for (list, mut tracks) in job.lists.iter().zip(chosen) {
            if !list.on || tracks.is_empty() {
                continue;
            }
            tracks.sort_by_key(|(at, _)| *at);
            let tracks = tracks.into_iter().map(|(_, track)| track);
            let playlist = match list.kind {
                Kind::Albums => {
                    for album in tracks {
                        saved.albums += tx.execute(
                            "INSERT OR IGNORE INTO saved_albums VALUES (?1, ?2, ?3, NULL, ?4, 'album', ?5)",
                            params![
                                album.video_id,
                                album.title,
                                artists_json(&album.artists),
                                album.thumbnail_url,
                                now()
                            ],
                        )?;
                    }
                    continue;
                }
                Kind::Artists => {
                    for artist in tracks {
                        saved.artists += tx.execute(
                            "INSERT OR IGNORE INTO followed_artists VALUES (?1, ?2, ?3, ?4)",
                            params![artist.video_id, artist.title, artist.thumbnail_url, now()],
                        )?;
                    }
                    continue;
                }
                Kind::Liked => LIKED_ID.to_string(),
                Kind::Playlist => {
                    let mut named =
                        tx.prepare("SELECT id FROM playlists WHERE name = ?1 AND is_liked = 0")?;
                    let there = named
                        .query_map([&list.name], |r| r.get::<_, String>(0))?
                        .collect::<rusqlite::Result<Vec<_>>>()?;
                    // Spotify may have two of one name.
                    match there.into_iter().find(|id| !used.contains(id)) {
                        Some(id) => id,
                        None => {
                            saved.playlists += 1;
                            tx.query_row(
                                "INSERT INTO playlists (id, name, is_liked, created_at, updated_at)
                                 VALUES (lower(hex(randomblob(16))), ?1, 0, ?2, ?2) RETURNING id",
                                params![list.name, now()],
                                |r| r.get(0),
                            )?
                        }
                    }
                }
            };
            for track in tracks {
                save_track(&tx, track)?;
                saved.tracks += usize::from(append(&tx, &playlist, &track.video_id)?);
            }
            used.insert(playlist);
        }
        if job.items.iter().all(|i| i.choice.is_none()) {
            return Err(invalid("Nothing chosen to save"));
        }
        for (uri, json) in matched {
            tx.execute(
                "INSERT OR REPLACE INTO spotify_matches VALUES (?1, ?2)",
                params![uri, json],
            )?;
        }
        tx.execute("DELETE FROM imports", [])?;
        tx.commit()?;
        Ok(saved)
    }

    fn import_named(&self, id: &str) -> Result<crate::import::Job> {
        self.current_import()?
            .filter(|job| job.id == id)
            .ok_or_else(|| AppError::new(Code::NotFound, "No such import"))
    }

    /// The first entry still waiting that a wanted list has.
    pub(crate) fn waiting_import(&self, id: &str) -> Result<Option<(usize, Item, Option<Kind>)>> {
        let db = self.db();
        let lists: Option<String> = db
            .query_row("SELECT lists_json FROM imports WHERE id = ?1", [id], |r| {
                r.get(0)
            })
            .optional()?;
        let Some(lists) = lists else {
            return Ok(None);
        };
        let lists: Vec<List> = serde_json::from_str(&lists).unwrap_or_default();
        let mut statement = db.prepare(
            "SELECT position, item_json FROM import_items
             WHERE import_id = ?1 AND json_extract(item_json, '$.status') = 'pending'
             ORDER BY position",
        )?;
        let mut rows = statement.query([id])?;
        while let Some(row) = rows.next()? {
            let item: Item = serde_json::from_str(&row.get::<_, String>(1)?)
                .map_err(|e| AppError::new(Code::Parse, e.to_string()))?;
            let mut wanted = item
                .places
                .iter()
                .filter_map(|p| lists.get(p.list).filter(|l| l.on));
            let kind = wanted.next().map(|l| l.kind);
            if kind.is_some() || item.places.is_empty() {
                return Ok(Some((row.get::<_, i64>(0)? as usize, item, kind)));
            }
        }
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::tests::{repo, track};
    use crate::import::{step, Songs};
    use async_trait::async_trait;

    const ZIP: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/spotify/my_spotify_data.zip"
    );

    #[test]
    fn reads_the_zip_and_nothing_else_in_it() {
        let (lists, items) = read(&[ZIP.into()]).unwrap();
        let kinds: Vec<Kind> = lists.iter().map(|l| l.kind).collect();
        for kind in [Kind::Liked, Kind::Albums, Kind::Artists, Kind::Playlist] {
            assert_eq!(kinds.iter().filter(|k| **k == kind).count(), 1, "{kind:?}");
        }
        assert!(items.iter().all(|i| i.status == Status::Pending));
        assert!(read(&[]).is_err());
    }

    fn export() -> (Vec<List>, Vec<Item>) {
        let mut export = Export::default();
        export
            .read(
                "Spotify Account Data/YourLibrary.json",
                r#"{"tracks":[{"artist":"Tyler, The Creator","album":"I","track":"See You","uri":"spotify:track:1"},
                    {"artist":"X","track":"","uri":"spotify:track:0"}],
                  "albums":[{"artist":"Ana","album":"Tides","uri":"spotify:album:1"}],
                  "shows":[],"artists":[{"name":"Ana","uri":"spotify:artist:1"}]}"#,
            )
            .unwrap();
        export
            .read(
                "PLAYLIST1.json",
                r#"{"playlists":[{"name":"Road","items":[
                    {"track":null,"episode":{"episodeName":"E"},"localTrack":null},
                    {"track":null,"localTrack":{"uri":"spotify:local:Bar%C4%B1%C5%9F+M:Al:A%3AB+C%2B:245"}},
                    {"track":{"trackName":"See You","artistName":"Tyler, The Creator","trackUri":"spotify:track:1"}}]},
                  {"name":"Empty","items":[]}]}"#,
            )
            .unwrap();
        export.read("StreamingHistory_music_0.json", "[").unwrap();
        assert_eq!(export.documents, 2);
        (export.lists, export.items)
    }

    #[test]
    fn a_song_in_two_lists_is_one_entry() {
        let (lists, items) = export();
        assert_eq!(lists.len(), 4);
        assert_eq!(items.len(), 4);
        assert_eq!(items[0].artists, ["Tyler, The Creator"]);
        let place = |list, at| Place { list, at };
        assert_eq!(items[0].places, [place(0, 0), place(3, 1)]);
        let file = &items[3];
        assert_eq!((file.title.as_str(), file.duration_sec), ("A:B C+", 245));
        assert_eq!(file.artists, ["Barış M"]);
        for broken in ["{\"tracks\": [", "{\"userName\": 1}"] {
            assert!(Export::default().read("YourLibrary.json", broken).is_err());
        }
        assert!(local("spotify:local:A:B::3").is_none());
    }

    /// Has every song, album and Artist it is asked for.
    struct Echo;

    fn echo(prefix: &str, query: &str) -> Vec<Track> {
        let (title, artist) = [("See You", "Tyler, The Creator"), ("A:B C+", "Barış M")]
            .into_iter()
            .chain([("Tides", "Ana"), ("Ana", "")])
            .find(|(title, _)| query.starts_with(title))
            .unwrap();
        vec![Track {
            title: title.into(),
            ..track(&format!("{prefix}{title}"), artist)
        }]
    }

    #[async_trait]
    impl Songs for Echo {
        async fn songs(&self, query: &str) -> Result<Vec<Track>> {
            Ok(echo("song ", query))
        }
        async fn by_id(&self, _: &str) -> Result<Track> {
            unreachable!()
        }
        async fn albums(&self, query: &str) -> Result<Vec<Track>> {
            Ok(echo("album ", query))
        }
        async fn artists(&self, query: &str) -> Result<Vec<Track>> {
            Ok(echo("artist ", query))
        }
    }

    #[tokio::test]
    async fn all_of_it_goes_where_it_was_and_only_once() {
        let (_dir, library) = repo();
        for round in 0..2 {
            let (lists, items) = export();
            let job = library.start_lists("Spotify", lists, items).unwrap();
            while step(&library, &Echo, &job.id).await.unwrap().is_some() {}
            let saved = library.save_lists(&job.id).unwrap();
            let wanted = if round == 0 {
                Saved {
                    tracks: 3,
                    playlists: 1,
                    albums: 1,
                    artists: 1,
                }
            } else {
                Saved::default()
            };
            assert_eq!(saved, wanted);
        }
        assert_eq!(library.liked().unwrap()[0].video_id, "song See You");
        let road = &library.playlists().unwrap()[1];
        assert_eq!(road.name, "Road");
        let tracks = library.playlist(&road.id).unwrap().tracks;
        let ids: Vec<_> = tracks.iter().map(|t| t.video_id.as_str()).collect();
        assert_eq!(ids, ["song A:B C+", "song See You"]);
        assert_eq!(library.saved_albums().unwrap()[0].browse_id, "album Tides");
        assert_eq!(library.followed_artists().unwrap()[0].name, "Ana");
        assert!(library.current_import().unwrap().is_none());
    }

    #[tokio::test]
    async fn what_was_matched_once_is_not_searched_for_again() {
        let (_dir, library) = repo();
        let (lists, items) = export();
        let job = library.start_lists("Spotify", lists, items).unwrap();
        library
            .choose_lists(&job.id, &[true, false, true, false])
            .unwrap();
        while step(&library, &Echo, &job.id).await.unwrap().is_some() {}
        library.save_lists(&job.id).unwrap();

        let (lists, mut items) = export();
        library.recall_matches(&mut items).unwrap();
        let known: Vec<_> = items.iter().map(|i| i.status == Status::Sure).collect();
        assert_eq!(known, [true, false, true, false]);
        let job = library.start_lists("Spotify", lists, items).unwrap();
        let mut steps = 0;
        while step(&library, &Echo, &job.id).await.unwrap().is_some() {
            steps += 1;
        }
        assert_eq!(steps, 2);
    }

    #[tokio::test]
    async fn a_list_that_is_not_wanted_is_neither_matched_nor_saved() {
        let (_dir, library) = repo();
        let (lists, items) = export();
        let job = library.start_lists("Spotify", lists, items).unwrap();
        library
            .choose_lists(&job.id, &[true, false, false, false])
            .unwrap();
        let mut steps = 0;
        while step(&library, &Echo, &job.id).await.unwrap().is_some() {
            steps += 1;
        }
        assert_eq!(steps, 1);
        let saved = library.save_lists(&job.id).unwrap();
        assert_eq!((saved.tracks, saved.playlists, saved.albums), (1, 0, 0));
        assert!(library.choose_lists(&job.id, &[true]).is_err());
    }
}
