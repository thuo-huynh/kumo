//! The user's Library and the light Catalog metadata cache, in one SQLite file.

use std::path::Path;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};

use crate::error::{AppError, Code, Result};
use crate::model::{AlbumRef, AlbumSummary, ArtistSummary, Track};

pub(crate) const LIKED_ID: &str = "liked";

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Playlist {
    pub id: String,
    pub name: String,
    pub is_liked: bool,
    pub track_count: u32,
    /// Spotify's picture of it, or the cover of its first Track.
    pub thumbnail_url: Option<String>,
    /// Without a picture of its own: up to four different covers of its first Tracks.
    pub covers: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PlaylistPage {
    pub playlist: Playlist,
    pub tracks: Vec<Track>,
}

/// A Track or Artist the user does not want played to them.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Block {
    pub kind: String,
    pub id: String,
    pub name: String,
    /// When a Snooze ends, in milliseconds.
    pub until: Option<i64>,
}

/// Lyrics timed on another recording of the song, such as the song itself for its music video.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct OtherTake {
    /// How long that recording is.
    pub seconds: f64,
    /// What the video itself calls the song, where the Catalog has it wrong.
    #[serde(default)]
    pub title: Option<String>,
    /// Its own times, as `.lrc`.
    pub synced: Option<String>,
    /// Whether the words shown are from it too.
    #[serde(default)]
    pub lent: bool,
    /// Fitting them to this video was tried, and is not sure enough to show.
    #[serde(default)]
    pub tried: bool,
}

/// What is remembered about one video's lyrics.
#[derive(Debug, Clone, Default)]
pub struct StoredLyrics {
    pub synced: Option<String>,
    pub plain: Option<String>,
    pub instrumental: bool,
    pub offset_ms: i64,
    pub disabled: bool,
    /// Whose words these are, where the source wants it said.
    pub credit: Option<String>,
    pub other: Option<OtherTake>,
}

pub struct LibraryRepo {
    db: Mutex<Connection>,
}

pub(crate) fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

pub(crate) fn artists_json(artists: &[String]) -> String {
    serde_json::to_string(artists).unwrap_or_else(|_| "[]".into())
}

fn artists(json: String) -> Vec<String> {
    serde_json::from_str(&json).unwrap_or_default()
}

pub(crate) fn track_from(row: &Row) -> rusqlite::Result<Track> {
    let album_title: Option<String> = row.get("album_title")?;
    let album_id: Option<String> = row.get("album_browse_id")?;
    Ok(Track {
        video_id: row.get("video_id")?,
        title: row.get("title")?,
        artists: artists(row.get("artists_json")?),
        artist_id: row.get("artist_id")?,
        album: album_title.map(|title| AlbumRef {
            browse_id: album_id,
            title,
        }),
        duration_sec: row.get("duration_sec")?,
        thumbnail_url: row.get("thumbnail_url")?,
        explicit: row.get("explicit")?,
    })
}

pub(crate) fn save_track(db: &Connection, t: &Track) -> Result<()> {
    if t.video_id.is_empty() {
        return Err(AppError::new(Code::InvalidInput, "Track has no videoId"));
    }
    db.execute(
        "INSERT INTO tracks (video_id, title, artists_json, artist_id, album_browse_id,
                             album_title, duration_sec, thumbnail_url, explicit)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
         ON CONFLICT(video_id) DO UPDATE SET
            title = excluded.title, artists_json = excluded.artists_json,
            artist_id = COALESCE(excluded.artist_id, artist_id),
            album_browse_id = COALESCE(excluded.album_browse_id, album_browse_id),
            album_title = COALESCE(excluded.album_title, album_title),
            duration_sec = MAX(excluded.duration_sec, duration_sec),
            thumbnail_url = COALESCE(excluded.thumbnail_url, thumbnail_url),
            explicit = excluded.explicit",
        params![
            t.video_id,
            t.title,
            artists_json(&t.artists),
            t.artist_id,
            t.album.as_ref().and_then(|a| a.browse_id.clone()),
            t.album.as_ref().map(|a| a.title.clone()),
            t.duration_sec,
            t.thumbnail_url,
            t.explicit
        ],
    )?;
    Ok(())
}

/// Appends a Track unless the playlist already has it.
pub(crate) fn append(db: &Connection, playlist_id: &str, video_id: &str) -> Result<bool> {
    let added = db.execute(
        "INSERT OR IGNORE INTO playlist_tracks (playlist_id, video_id, position, added_at)
         SELECT ?1, ?2, COALESCE(MAX(position) + 1, 0), ?3
         FROM playlist_tracks WHERE playlist_id = ?1",
        params![playlist_id, video_id, now()],
    )?;
    Ok(added > 0)
}

fn ordered_ids(db: &Connection, playlist_id: &str) -> Result<Vec<String>> {
    let mut statement = db
        .prepare("SELECT video_id FROM playlist_tracks WHERE playlist_id = ?1 ORDER BY position")?;
    let ids = statement
        .query_map([playlist_id], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(ids)
}

fn renumber(db: &Connection, playlist_id: &str, ids: &[String]) -> Result<()> {
    for (position, video_id) in ids.iter().enumerate() {
        db.execute(
            "UPDATE playlist_tracks SET position = ?3 WHERE playlist_id = ?1 AND video_id = ?2",
            params![playlist_id, video_id, position as i64],
        )?;
    }
    Ok(())
}

fn drop_orphans(db: &Connection) -> Result<()> {
    db.execute(
        "DELETE FROM tracks WHERE video_id NOT IN (SELECT video_id FROM playlist_tracks)",
        [],
    )?;
    Ok(())
}

fn valid_name(name: &str) -> Result<&str> {
    let name = name.trim();
    if name.is_empty() {
        return Err(AppError::new(Code::InvalidInput, "Playlist name is empty"));
    }
    Ok(name)
}

/// The playlist must exist; `editable` also refuses Liked Songs.
fn require(db: &Connection, id: &str, editable: bool) -> Result<()> {
    let liked: Option<bool> = db
        .query_row("SELECT is_liked FROM playlists WHERE id = ?1", [id], |r| {
            r.get(0)
        })
        .optional()?;
    match liked {
        None => Err(AppError::new(Code::NotFound, "Library playlist not found")),
        Some(true) if editable => Err(AppError::new(
            Code::InvalidInput,
            "Liked Songs cannot be renamed or deleted",
        )),
        _ => Ok(()),
    }
}

const PLAYLIST_SELECT: &str = "SELECT p.id, p.name, p.is_liked,
        (SELECT COUNT(*) FROM playlist_tracks t WHERE t.playlist_id = p.id),
        COALESCE(
            (SELECT cover FROM spotify_lists s WHERE s.playlist_id = p.id),
            (SELECT t.thumbnail_url FROM playlist_tracks e JOIN tracks t ON t.video_id = e.video_id
             WHERE e.playlist_id = p.id ORDER BY e.position LIMIT 1)),
        CASE WHEN EXISTS (SELECT 1 FROM spotify_lists s WHERE s.playlist_id = p.id AND s.cover IS NOT NULL)
            THEN '[]' ELSE (
                SELECT json_group_array(url) FROM (
                    SELECT url FROM (
                        SELECT t.thumbnail_url AS url, e.position AS at
                        FROM playlist_tracks e JOIN tracks t ON t.video_id = e.video_id
                        WHERE e.playlist_id = p.id ORDER BY e.position LIMIT 40)
                    WHERE url IS NOT NULL GROUP BY url ORDER BY MIN(at) LIMIT 4)) END
     FROM playlists p";

fn playlist_from(row: &Row) -> rusqlite::Result<Playlist> {
    Ok(Playlist {
        id: row.get(0)?,
        name: row.get(1)?,
        is_liked: row.get(2)?,
        track_count: row.get(3)?,
        thumbnail_url: row.get(4)?,
        covers: serde_json::from_str(&row.get::<_, String>(5)?).unwrap_or_default(),
    })
}

/// Schema steps in order. `PRAGMA user_version` counts the ones already applied, so a
/// step is never edited once released: add a new one. The first is the M1 schema,
/// which M1 created without a version, hence `IF NOT EXISTS`.
const MIGRATIONS: &[&str] = &[
    "CREATE TABLE IF NOT EXISTS tracks (
                video_id TEXT PRIMARY KEY, title TEXT NOT NULL, artists_json TEXT NOT NULL,
                artist_id TEXT, album_browse_id TEXT, album_title TEXT,
                duration_sec INTEGER NOT NULL, thumbnail_url TEXT, explicit INTEGER NOT NULL);
             CREATE TABLE IF NOT EXISTS playlists (
                id TEXT PRIMARY KEY, name TEXT NOT NULL, is_liked INTEGER NOT NULL DEFAULT 0,
                created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL);
             CREATE TABLE IF NOT EXISTS playlist_tracks (
                playlist_id TEXT NOT NULL REFERENCES playlists(id) ON DELETE CASCADE,
                video_id TEXT NOT NULL REFERENCES tracks(video_id),
                position INTEGER NOT NULL, added_at INTEGER NOT NULL,
                PRIMARY KEY (playlist_id, video_id));
             CREATE TABLE IF NOT EXISTS saved_albums (
                browse_id TEXT PRIMARY KEY, title TEXT NOT NULL, artists_json TEXT NOT NULL,
                year TEXT, thumbnail_url TEXT, kind TEXT NOT NULL, saved_at INTEGER NOT NULL);
             CREATE TABLE IF NOT EXISTS followed_artists (
                channel_id TEXT PRIMARY KEY, name TEXT NOT NULL, thumbnail_url TEXT,
                followed_at INTEGER NOT NULL);
             CREATE TABLE IF NOT EXISTS catalog_cache (
                key TEXT PRIMARY KEY, payload_json TEXT NOT NULL, fetched_at INTEGER NOT NULL);",
    "CREATE TABLE lyrics (
        video_id TEXT PRIMARY KEY, synced TEXT, plain TEXT,
        instrumental INTEGER NOT NULL DEFAULT 0, offset_ms INTEGER NOT NULL DEFAULT 0,
        disabled INTEGER NOT NULL DEFAULT 0);",
    "CREATE TABLE sources (video_id TEXT PRIMARY KEY, source_id TEXT NOT NULL);
     CREATE TABLE blocks (
        kind TEXT NOT NULL, id TEXT NOT NULL, name TEXT NOT NULL, until INTEGER,
        PRIMARY KEY (kind, id));",
    crate::history::SCHEMA,
    crate::queues::SCHEMA,
    crate::rules::SCHEMA,
    crate::analysis::SCHEMA,
    crate::headphones::SCHEMA,
    crate::radio::taste::SCHEMA,
    crate::radio::taste::UNTAUGHT_SCHEMA,
    crate::import::SCHEMA,
    crate::scrobble::SCHEMA,
    crate::downloads::SCHEMA,
    crate::local::SCHEMA,
    crate::spoken::SCHEMA,
    crate::stations::SCHEMA,
    crate::scrobble::SERVICES,
    crate::spotify::SCHEMA,
    crate::spotify::MATCHES,
    crate::spotify::SYNC,
    crate::spotify::COVERS,
    crate::history::SEARCHES,
    crate::spoken::CAPTIONS,
    "ALTER TABLE lyrics ADD COLUMN credit TEXT;
     ALTER TABLE lyrics ADD COLUMN other_json TEXT;",
    crate::spotify::SEEN,
];

/// A database as an older Kumo left it, with only the first `steps` of the schema.
#[cfg(test)]
pub(crate) fn create_at(path: &Path, steps: usize) -> Connection {
    let db = Connection::open(path).unwrap();
    for step in &MIGRATIONS[..steps] {
        db.execute_batch(step).unwrap();
    }
    db.pragma_update(None, "user_version", steps as u32)
        .unwrap();
    db
}

fn migrate(db: &Connection) -> Result<()> {
    let applied: u32 = db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    for (index, step) in MIGRATIONS.iter().enumerate().skip(applied as usize) {
        let tx = db.unchecked_transaction()?;
        tx.execute_batch(step)?;
        tx.pragma_update(None, "user_version", index as u32 + 1)?;
        tx.commit()?;
    }
    Ok(())
}

impl LibraryRepo {
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let db = Connection::open(path)?;
        db.pragma_update(None, "foreign_keys", true)?;
        db.query_row("PRAGMA journal_mode = WAL", [], |_| Ok(()))?;
        migrate(&db)?;
        db.execute(
            "INSERT OR IGNORE INTO playlists (id, name, is_liked, created_at, updated_at)
             VALUES (?1, 'Liked Songs', 1, ?2, ?2)",
            params![LIKED_ID, now()],
        )?;
        Ok(Self { db: Mutex::new(db) })
    }

    pub(crate) fn db(&self) -> std::sync::MutexGuard<'_, Connection> {
        self.db.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Returns whether the Track is liked afterwards.
    pub fn toggle_liked(&self, track: &Track) -> Result<bool> {
        let mut db = self.db();
        let tx = db.transaction()?;
        let removed = tx.execute(
            "DELETE FROM playlist_tracks WHERE playlist_id = ?1 AND video_id = ?2",
            params![LIKED_ID, track.video_id],
        )?;
        if removed == 0 {
            save_track(&tx, track)?;
            append(&tx, LIKED_ID, &track.video_id)?;
        } else {
            let ids = ordered_ids(&tx, LIKED_ID)?;
            renumber(&tx, LIKED_ID, &ids)?;
            drop_orphans(&tx)?;
        }
        tx.commit()?;
        Ok(removed == 0)
    }

    pub fn liked(&self) -> Result<Vec<Track>> {
        Ok(self.playlist(LIKED_ID)?.tracks)
    }

    pub fn playlists(&self) -> Result<Vec<Playlist>> {
        let db = self.db();
        let mut statement = db.prepare(&format!(
            "{PLAYLIST_SELECT} ORDER BY p.is_liked DESC, p.created_at, p.id"
        ))?;
        let rows = statement
            .query_map([], playlist_from)?
            .collect::<rusqlite::Result<_>>()?;
        Ok(rows)
    }

    pub fn playlist(&self, id: &str) -> Result<PlaylistPage> {
        let db = self.db();
        let playlist = db
            .query_row(
                &format!("{PLAYLIST_SELECT} WHERE p.id = ?1"),
                [id],
                playlist_from,
            )
            .optional()?
            .ok_or_else(|| AppError::new(Code::NotFound, "Library playlist not found"))?;
        let mut statement = db.prepare(
            "SELECT t.* FROM playlist_tracks p JOIN tracks t ON t.video_id = p.video_id
             WHERE p.playlist_id = ?1 ORDER BY p.position",
        )?;
        let tracks = statement
            .query_map([id], track_from)?
            .collect::<rusqlite::Result<_>>()?;
        Ok(PlaylistPage { playlist, tracks })
    }

    pub fn create_playlist(&self, name: &str) -> Result<Playlist> {
        let name = valid_name(name)?;
        let db = self.db();
        let id: String = db.query_row("SELECT lower(hex(randomblob(16)))", [], |r| r.get(0))?;
        db.execute(
            "INSERT INTO playlists (id, name, is_liked, created_at, updated_at)
             VALUES (?1, ?2, 0, ?3, ?3)",
            params![id, name, now()],
        )?;
        Ok(Playlist {
            id,
            name: name.to_string(),
            is_liked: false,
            track_count: 0,
            thumbnail_url: None,
            covers: Vec::new(),
        })
    }

    pub fn rename_playlist(&self, id: &str, name: &str) -> Result<()> {
        let name = valid_name(name)?;
        let db = self.db();
        require(&db, id, true)?;
        db.execute(
            "UPDATE playlists SET name = ?2, updated_at = ?3 WHERE id = ?1",
            params![id, name, now()],
        )?;
        Ok(())
    }

    pub fn delete_playlist(&self, id: &str) -> Result<()> {
        let mut db = self.db();
        let tx = db.transaction()?;
        require(&tx, id, true)?;
        tx.execute("DELETE FROM playlists WHERE id = ?1", [id])?;
        drop_orphans(&tx)?;
        tx.commit()?;
        Ok(())
    }

    /// Returns false when the playlist already had the Track.
    pub fn add_track(&self, playlist_id: &str, track: &Track) -> Result<bool> {
        let mut db = self.db();
        let tx = db.transaction()?;
        require(&tx, playlist_id, false)?;
        save_track(&tx, track)?;
        let added = append(&tx, playlist_id, &track.video_id)?;
        tx.commit()?;
        Ok(added)
    }

    pub fn remove_track(&self, playlist_id: &str, video_id: &str) -> Result<()> {
        let mut db = self.db();
        let tx = db.transaction()?;
        require(&tx, playlist_id, false)?;
        tx.execute(
            "DELETE FROM playlist_tracks WHERE playlist_id = ?1 AND video_id = ?2",
            params![playlist_id, video_id],
        )?;
        let ids = ordered_ids(&tx, playlist_id)?;
        renumber(&tx, playlist_id, &ids)?;
        drop_orphans(&tx)?;
        tx.commit()?;
        Ok(())
    }

    /// `ids` must be exactly the playlist's Tracks, in their new order.
    pub fn reorder(&self, playlist_id: &str, ids: &[String]) -> Result<()> {
        let mut db = self.db();
        let tx = db.transaction()?;
        require(&tx, playlist_id, false)?;
        let mut current = ordered_ids(&tx, playlist_id)?;
        let mut wanted = ids.to_vec();
        current.sort();
        wanted.sort();
        if current != wanted {
            return Err(AppError::new(
                Code::InvalidInput,
                "New order must contain every Track once",
            ));
        }
        renumber(&tx, playlist_id, ids)?;
        tx.commit()?;
        Ok(())
    }

    /// Returns whether the Album is saved afterwards.
    pub fn toggle_saved_album(&self, album: &AlbumSummary) -> Result<bool> {
        let db = self.db();
        if db.execute(
            "DELETE FROM saved_albums WHERE browse_id = ?1",
            [&album.browse_id],
        )? > 0
        {
            return Ok(false);
        }
        db.execute(
            "INSERT INTO saved_albums VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                album.browse_id,
                album.title,
                artists_json(&album.artists),
                album.year,
                album.thumbnail_url,
                album.kind,
                now()
            ],
        )?;
        Ok(true)
    }

    pub fn saved_albums(&self) -> Result<Vec<AlbumSummary>> {
        let db = self.db();
        let mut statement = db.prepare(
            "SELECT browse_id, title, artists_json, year, thumbnail_url, kind
             FROM saved_albums ORDER BY saved_at DESC",
        )?;
        let rows = statement
            .query_map([], |r| {
                Ok(AlbumSummary {
                    browse_id: r.get(0)?,
                    title: r.get(1)?,
                    artists: artists(r.get(2)?),
                    year: r.get(3)?,
                    thumbnail_url: r.get(4)?,
                    kind: r.get(5)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        Ok(rows)
    }

    /// Returns whether the Artist is followed afterwards.
    pub fn toggle_followed_artist(&self, artist: &ArtistSummary) -> Result<bool> {
        let db = self.db();
        if db.execute(
            "DELETE FROM followed_artists WHERE channel_id = ?1",
            [&artist.channel_id],
        )? > 0
        {
            return Ok(false);
        }
        db.execute(
            "INSERT INTO followed_artists VALUES (?1, ?2, ?3, ?4)",
            params![artist.channel_id, artist.name, artist.thumbnail_url, now()],
        )?;
        Ok(true)
    }

    pub fn followed_artists(&self) -> Result<Vec<ArtistSummary>> {
        let db = self.db();
        let mut statement = db.prepare(
            "SELECT channel_id, name, thumbnail_url FROM followed_artists ORDER BY followed_at DESC",
        )?;
        let rows = statement
            .query_map([], |r| {
                Ok(ArtistSummary {
                    channel_id: r.get(0)?,
                    name: r.get(1)?,
                    thumbnail_url: r.get(2)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        Ok(rows)
    }

    pub fn lyrics(&self, video_id: &str) -> Result<Option<StoredLyrics>> {
        Ok(self
            .db()
            .query_row(
                "SELECT synced, plain, instrumental, offset_ms, disabled, credit, other_json
                 FROM lyrics WHERE video_id = ?1",
                [video_id],
                |r| {
                    Ok(StoredLyrics {
                        synced: r.get(0)?,
                        plain: r.get(1)?,
                        instrumental: r.get(2)?,
                        offset_ms: r.get(3)?,
                        disabled: r.get(4)?,
                        credit: r.get(5)?,
                        other: r
                            .get::<_, Option<String>>(6)?
                            .and_then(|json| serde_json::from_str(&json).ok()),
                    })
                },
            )
            .optional()?)
    }

    pub fn save_lyrics(&self, video_id: &str, l: &StoredLyrics) -> Result<()> {
        let other = l
            .other
            .as_ref()
            .and_then(|other| serde_json::to_string(other).ok());
        self.db().execute(
            "INSERT OR REPLACE INTO lyrics
             (video_id, synced, plain, instrumental, offset_ms, disabled, credit, other_json)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                video_id,
                l.synced,
                l.plain,
                l.instrumental,
                l.offset_ms,
                l.disabled,
                l.credit,
                other
            ],
        )?;
        Ok(())
    }

    /// A compact copy of the whole database.
    pub fn copy_to(&self, path: &Path) -> Result<()> {
        self.db()
            .execute("VACUUM INTO ?1", [path.to_string_lossy()])?;
        Ok(())
    }

    /// Replaces the user's data with that of another Kumo database, upgrading it first.
    /// What that database was made too early to hold stays as it is.
    pub fn replace_from(&self, path: &Path) -> Result<()> {
        // Asked before the upgrade below adds the missing tables, empty.
        let held: Vec<String> =
            Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?
                .prepare("SELECT name FROM sqlite_master WHERE type = 'table'")?
                .query_map([], |r| r.get(0))?
                .collect::<rusqlite::Result<_>>()?;
        let held = |table: &str| held.iter().any(|t| t == table);
        // Opening migrates an older backup and rejects a file that is not a database.
        drop(LibraryRepo::open(path)?);
        let db = self.db();
        db.execute("ATTACH DATABASE ?1 AS backup", [path.to_string_lossy()])?;
        let copy = || -> Result<()> {
            let tx = db.unchecked_transaction()?;
            // A table comes after the ones it refers to: emptied in reverse, filled in order.
            const TABLES: &[&str] = &[
                "tracks",
                "playlists",
                "playlist_tracks",
                "saved_albums",
                "followed_artists",
                "lyrics",
                "sources",
                "blocks",
                "history_tracks",
                "plays",
                "queues",
                "rule_playlists",
                "headphone_profiles",
                "headphone_devices",
                "taste_reset",
                "untaught",
                "local_folders",
                "local_files",
                "shows",
                "episodes",
                "heard_until",
                "stations",
            ];
            for table in TABLES.iter().rev().filter(|t| held(t)) {
                tx.execute(&format!("DELETE FROM main.{table}"), [])?;
            }
            for table in TABLES.iter().filter(|t| held(t)) {
                tx.execute(
                    &format!("INSERT INTO main.{table} SELECT * FROM backup.{table}"),
                    [],
                )?;
            }
            // Worked out from the audio, not made by the user: only added to.
            if held("analysis") {
                tx.execute(
                    "INSERT OR REPLACE INTO main.analysis SELECT * FROM backup.analysis",
                    [],
                )?;
            }
            tx.commit()?;
            Ok(())
        };
        let result = copy();
        db.execute("DETACH DATABASE backup", [])?;
        result
    }

    /// The video whose audio is played for `video_id`.
    pub fn source_of(&self, video_id: &str) -> Result<String> {
        let source = self
            .db()
            .query_row(
                "SELECT source_id FROM sources WHERE video_id = ?1",
                [video_id],
                |r| r.get(0),
            )
            .optional()?;
        Ok(source.unwrap_or_else(|| video_id.to_string()))
    }

    /// `None`, or the Track itself, goes back to its own audio.
    pub fn set_source(&self, video_id: &str, source_id: Option<&str>) -> Result<()> {
        match source_id.filter(|s| *s != video_id) {
            Some(source) => self.db().execute(
                "INSERT OR REPLACE INTO sources VALUES (?1, ?2)",
                params![video_id, source],
            )?,
            None => self
                .db()
                .execute("DELETE FROM sources WHERE video_id = ?1", [video_id])?,
        };
        Ok(())
    }

    /// Blocks in force; a Snooze that has ended is dropped.
    pub fn blocks(&self) -> Result<Vec<Block>> {
        let db = self.db();
        db.execute("DELETE FROM blocks WHERE until <= ?1", [now()])?;
        let mut statement = db.prepare("SELECT kind, id, name, until FROM blocks ORDER BY name")?;
        let rows = statement
            .query_map([], |r| {
                Ok(Block {
                    kind: r.get(0)?,
                    id: r.get(1)?,
                    name: r.get(2)?,
                    until: r.get(3)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        Ok(rows)
    }

    /// `days` makes it a Snooze; without it the block stays until removed.
    pub fn block(&self, kind: &str, id: &str, name: &str, days: Option<u32>) -> Result<()> {
        if !matches!(kind, "track" | "artist") || id.is_empty() {
            return Err(AppError::new(Code::InvalidInput, "Nothing to block"));
        }
        let until = days.map(|d| now() + i64::from(d) * 24 * 60 * 60 * 1000);
        self.db().execute(
            "INSERT OR REPLACE INTO blocks VALUES (?1, ?2, ?3, ?4)",
            params![kind, id, name, until],
        )?;
        Ok(())
    }

    pub fn unblock(&self, kind: &str, id: &str) -> Result<()> {
        self.db().execute(
            "DELETE FROM blocks WHERE kind = ?1 AND id = ?2",
            params![kind, id],
        )?;
        Ok(())
    }

    /// Cached Catalog JSON no older than `max_age_ms`.
    pub fn cache_get(&self, key: &str, max_age_ms: i64) -> Result<Option<String>> {
        Ok(self
            .db()
            .query_row(
                "SELECT payload_json FROM catalog_cache WHERE key = ?1 AND fetched_at >= ?2",
                params![key, now() - max_age_ms],
                |r| r.get(0),
            )
            .optional()?)
    }

    /// Stores a page and keeps only the 200 newest.
    pub fn cache_put(&self, key: &str, payload: &str) -> Result<()> {
        let db = self.db();
        db.execute(
            "INSERT OR REPLACE INTO catalog_cache VALUES (?1, ?2, ?3)",
            params![key, payload, now()],
        )?;
        db.execute(
            "DELETE FROM catalog_cache WHERE key NOT IN
             (SELECT key FROM catalog_cache ORDER BY fetched_at DESC LIMIT 200)",
            [],
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo() -> (tempfile::TempDir, LibraryRepo) {
        let dir = tempfile::tempdir().unwrap();
        let repo = LibraryRepo::open(&dir.path().join("kumo.db")).unwrap();
        (dir, repo)
    }

    #[test]
    fn upgrades_an_unversioned_m1_database_and_keeps_its_data() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("kumo.db");
        {
            let db = Connection::open(&path).unwrap();
            db.execute_batch(MIGRATIONS[0]).unwrap();
            db.execute("INSERT INTO playlists VALUES ('p', 'Old', 0, 1, 1)", [])
                .unwrap();
        }
        for _ in 0..2 {
            let repo = LibraryRepo::open(&path).unwrap();
            assert!(repo.playlists().unwrap().iter().any(|p| p.name == "Old"));
            let version: u32 = repo
                .db()
                .query_row("PRAGMA user_version", [], |r| r.get(0))
                .unwrap();
            assert_eq!(version as usize, MIGRATIONS.len());
        }
    }

    fn track(id: &str) -> Track {
        Track {
            video_id: id.into(),
            title: format!("Title {id}"),
            artists: vec!["A".into()],
            artist_id: Some("UC1".into()),
            album: Some(AlbumRef {
                browse_id: Some("MPRE1".into()),
                title: "Al".into(),
            }),
            duration_sec: 10,
            thumbnail_url: Some("art".into()),
            explicit: true,
        }
    }

    fn ids(tracks: &[Track]) -> Vec<&str> {
        tracks.iter().map(|t| t.video_id.as_str()).collect()
    }

    #[test]
    fn like_toggles_and_keeps_metadata() {
        let (_dir, repo) = repo();
        assert!(repo.toggle_liked(&track("a")).unwrap());
        assert_eq!(repo.liked().unwrap(), vec![track("a")]);
        assert!(!repo.toggle_liked(&track("a")).unwrap());
        assert!(repo.liked().unwrap().is_empty());
    }

    #[test]
    fn a_playlist_shows_up_to_four_different_covers() {
        let (_dir, repo) = repo();
        let id = repo.create_playlist("Mix").unwrap().id;
        assert!(repo.playlist(&id).unwrap().playlist.covers.is_empty());
        for (video_id, cover) in [
            ("a", "1"),
            ("b", "1"),
            ("c", "2"),
            ("d", "3"),
            ("e", "4"),
            ("f", "5"),
        ] {
            let track = Track {
                thumbnail_url: Some(cover.into()),
                ..track(video_id)
            };
            repo.add_track(&id, &track).unwrap();
        }
        assert_eq!(
            repo.playlist(&id).unwrap().playlist.covers,
            ["1", "2", "3", "4"]
        );
    }

    #[test]
    fn liked_songs_cannot_be_renamed_or_deleted() {
        let (_dir, repo) = repo();
        assert_eq!(
            repo.rename_playlist(LIKED_ID, "x").unwrap_err().code,
            Code::InvalidInput
        );
        assert_eq!(
            repo.delete_playlist(LIKED_ID).unwrap_err().code,
            Code::InvalidInput
        );
    }

    #[test]
    fn playlist_lifecycle() {
        let (_dir, repo) = repo();
        assert_eq!(
            repo.create_playlist("  ").unwrap_err().code,
            Code::InvalidInput
        );
        let p = repo.create_playlist(" Mix ").unwrap();
        assert_eq!(p.name, "Mix");
        repo.rename_playlist(&p.id, "New").unwrap();
        assert_eq!(repo.playlist(&p.id).unwrap().playlist.name, "New");
        repo.add_track(&p.id, &track("a")).unwrap();
        repo.delete_playlist(&p.id).unwrap();
        assert_eq!(repo.playlist(&p.id).unwrap_err().code, Code::NotFound);
        assert_eq!(repo.playlists().unwrap().len(), 1);
        let left: u32 = repo
            .db()
            .query_row("SELECT COUNT(*) FROM tracks", [], |r| r.get(0))
            .unwrap();
        assert_eq!(left, 0);
    }

    #[test]
    fn add_dedupes_remove_and_reorder_keep_positions() {
        let (_dir, repo) = repo();
        let p = repo.create_playlist("Mix").unwrap();
        assert!(repo.add_track(&p.id, &track("a")).unwrap());
        assert!(!repo.add_track(&p.id, &track("a")).unwrap());
        repo.add_track(&p.id, &track("b")).unwrap();
        repo.add_track(&p.id, &track("c")).unwrap();
        repo.remove_track(&p.id, "b").unwrap();
        repo.add_track(&p.id, &track("d")).unwrap();
        let order = ["d".to_string(), "a".into(), "c".into()];
        repo.reorder(&p.id, &order).unwrap();
        assert_eq!(ids(&repo.playlist(&p.id).unwrap().tracks), ["d", "a", "c"]);
        assert_eq!(
            repo.reorder(&p.id, &order[..2]).unwrap_err().code,
            Code::InvalidInput
        );
    }

    #[test]
    fn saved_albums_followed_artists_and_reopening() {
        let (dir, repo) = repo();
        let album = AlbumSummary {
            browse_id: "MPRE1".into(),
            title: "Al".into(),
            artists: vec![],
            year: None,
            thumbnail_url: None,
            kind: "album".into(),
        };
        let artist = ArtistSummary {
            channel_id: "UC1".into(),
            name: "Ar".into(),
            thumbnail_url: None,
        };
        assert!(repo.toggle_saved_album(&album).unwrap());
        assert!(repo.toggle_followed_artist(&artist).unwrap());
        repo.toggle_liked(&track("a")).unwrap();
        drop(repo);
        let repo = LibraryRepo::open(&dir.path().join("kumo.db")).unwrap();
        assert_eq!(repo.saved_albums().unwrap(), vec![album.clone()]);
        assert_eq!(repo.followed_artists().unwrap(), vec![artist.clone()]);
        assert_eq!(repo.liked().unwrap().len(), 1);
        assert!(!repo.toggle_saved_album(&album).unwrap());
        assert!(!repo.toggle_followed_artist(&artist).unwrap());
    }

    #[test]
    fn cache_respects_age() {
        let (_dir, repo) = repo();
        repo.cache_put("home", "[1]").unwrap();
        assert_eq!(
            repo.cache_get("home", 60_000).unwrap().as_deref(),
            Some("[1]")
        );
        assert_eq!(repo.cache_get("home", -1).unwrap(), None);
        assert_eq!(repo.cache_get("other", 60_000).unwrap(), None);
    }

    #[test]
    fn a_changed_source_is_remembered_and_blocks_end() {
        let dir = tempfile::tempdir().unwrap();
        let repo = LibraryRepo::open(&dir.path().join("kumo.db")).unwrap();
        assert_eq!(repo.source_of("a").unwrap(), "a");
        repo.set_source("a", Some("b")).unwrap();
        assert_eq!(repo.source_of("a").unwrap(), "b");
        repo.set_source("a", Some("a")).unwrap();
        assert_eq!(repo.source_of("a").unwrap(), "a");

        repo.block("track", "a", "Song", None).unwrap();
        repo.block("artist", "UC1", "Artist", Some(30)).unwrap();
        repo.block("track", "old", "Old", Some(0)).unwrap();
        assert!(repo.block("genre", "x", "x", None).is_err());
        let ids: Vec<_> = repo.blocks().unwrap().into_iter().map(|b| b.id).collect();
        assert_eq!(ids, ["UC1", "a"]);
        repo.unblock("track", "a").unwrap();
        assert_eq!(repo.blocks().unwrap().len(), 1);
    }
}
