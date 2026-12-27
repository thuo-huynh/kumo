//! Brings the account's library into Kumo's by itself: at once under Spotify's own addresses
//! (`Origin::Spotify`), each of which gives way to the Catalog's copy once that is found,
//! which is when it is first played, opened or downloaded. What was brought in is written down, so what the user takes out of Kumo stays out. Playlists of other people follow theirs;
//! everything else is only ever added to.

use std::collections::HashSet;

use rusqlite::{params, Connection, OptionalExtension};

use super::account::{Library, Source};
use super::Kind;
use crate::error::{AppError, Code, Result};
use crate::import::{settle, settle_named, Item, Songs};
use crate::library::{append, artists_json, now, save_track, LibraryRepo, LIKED_ID};
use crate::model::{AlbumRef, Track};

/// Schema step: what syncing put where.
pub const SCHEMA: &str = "
    CREATE TABLE spotify_lists (address TEXT PRIMARY KEY, playlist_id TEXT NOT NULL);
    CREATE TABLE spotify_placed (
        address TEXT NOT NULL, uri TEXT NOT NULL, kumo_id TEXT NOT NULL,
        PRIMARY KEY (address, uri));";

/// Schema step: the pictures of Spotify's playlists.
pub const COVERS: &str = "ALTER TABLE spotify_lists ADD COLUMN cover TEXT;";

/// Schema step: what was shown of Spotify's outside the Library, so that it can still be
/// looked for from a Queue or a pin after Kumo starts again.
pub const SEEN: &str = "
    CREATE TABLE spotify_seen (
        uri TEXT PRIMARY KEY, title TEXT NOT NULL, artists_json TEXT NOT NULL,
        duration_sec INTEGER NOT NULL, seen_at INTEGER NOT NULL);";
/// The oldest go first.
const MOST_SEEN: usize = 20_000;

/// Puts everything in `read` where it belongs, by Spotify's own names and covers. Asks the
/// Catalog nothing: that is for when something is played, opened or downloaded (`find`).
/// Returns how much of the Library changed.
pub fn bring_in(library: &LibraryRepo, mut read: Library) -> Result<usize> {
    library.recall_matches(&mut read.items)?;
    let mut changes = 0;
    for (at, source) in read.sources.iter().enumerate() {
        changes += library.place(&read, at, source)?;
    }
    Ok(changes)
}

async fn look_up(
    library: &LibraryRepo,
    songs: &dyn Songs,
    uri: &str,
    kind: Kind,
    mut item: Item,
) -> Result<Track> {
    match kind {
        Kind::Albums | Kind::Artists => settle_named(songs, &mut item, kind).await?,
        _ => settle(songs, &mut item).await?,
    }
    let found = item.choice.and_then(|c| item.candidates.get(c));
    let track =
        found.ok_or_else(|| AppError::new(Code::NotFound, "The Catalog does not have this"))?;
    library.settled(uri, track)?;
    Ok(track.clone())
}

/// The Catalog's copy of one song, Album or Artist, looked for now unless it is known. An
/// Album or an Artist comes in the shape of a Track.
pub async fn find(library: &LibraryRepo, songs: &dyn Songs, uri: &str) -> Result<Track> {
    if let Some(track) = library.match_of(uri)? {
        library.settled(uri, &track)?;
        return Ok(track);
    }
    let known = library.unmatched()?;
    let known = known
        .into_iter()
        .find(|(_, item)| item.uri.as_deref() == Some(uri));
    let known = match known {
        Some(known) => Some(known),
        None => library.seen(uri)?,
    };
    let (kind, item) =
        known.ok_or_else(|| AppError::new(Code::NotFound, "Kumo does not know this"))?;
    look_up(library, songs, uri, kind, item).await
}

/// What the Library shows for an entry: the Catalog's copy, or Spotify's until it is found.
pub(super) fn shown(item: &Item, uri: &str) -> Track {
    let found = item.choice.and_then(|c| item.candidates.get(c));
    found.cloned().unwrap_or_else(|| Track {
        video_id: uri.to_string(),
        title: item.title.clone(),
        artists: item.artists.clone(),
        artist_id: None,
        album: item.album.clone().map(|title| AlbumRef {
            browse_id: None,
            title,
        }),
        duration_sec: item.duration_sec,
        thumbnail_url: item.cover.clone(),
        explicit: item.explicit,
    })
}

/// The playlist a list goes to. `None` when the user deleted it.
fn target(db: &Connection, name: &str, source: &Source) -> Result<Option<String>> {
    let address = &source.address;
    let known: Option<String> = db
        .query_row(
            "SELECT playlist_id FROM spotify_lists WHERE address = ?1",
            [address],
            |r| r.get(0),
        )
        .optional()?;
    if let Some(id) = known {
        db.execute(
            "UPDATE spotify_lists SET cover = ?2 WHERE address = ?1",
            params![address, source.cover],
        )?;
        let there: bool = db.query_row(
            "SELECT EXISTS (SELECT 1 FROM playlists WHERE id = ?1)",
            [&id],
            |r| r.get(0),
        )?;
        return Ok(there.then_some(id));
    }
    // One of the same name, as an import from Spotify made it, unless another list has it.
    let same: Option<String> = db
        .query_row(
            "SELECT id FROM playlists WHERE name = ?1 AND is_liked = 0
             AND id NOT IN (SELECT playlist_id FROM spotify_lists)",
            [name],
            |r| r.get(0),
        )
        .optional()?;
    let id = match same {
        Some(id) => id,
        None => db.query_row(
            "INSERT INTO playlists (id, name, is_liked, created_at, updated_at)
             VALUES (lower(hex(randomblob(16))), ?1, 0, ?2, ?2) RETURNING id",
            params![name, now()],
            |r| r.get(0),
        )?,
    };
    db.execute(
        "INSERT INTO spotify_lists VALUES (?1, ?2, ?3)",
        params![address, id, source.cover],
    )?;
    Ok(Some(id))
}

impl LibraryRepo {
    /// Everything in the Library that has only Spotify's address, songs first.
    fn unmatched(&self) -> Result<Vec<(Kind, Item)>> {
        let db = self.db();
        let mut statement = db.prepare(
            "SELECT 0 AS part, rowid AS at, video_id, title, artists_json, duration_sec
             FROM tracks WHERE video_id LIKE 'spotify:%'
             UNION ALL SELECT 1, rowid, browse_id, title, artists_json, 0
             FROM saved_albums WHERE browse_id LIKE 'spotify:%'
             UNION ALL SELECT 2, rowid, channel_id, name, '[]', 0
             FROM followed_artists WHERE channel_id LIKE 'spotify:%'
             ORDER BY part, at",
        )?;
        let rows = statement.query_map([], |r| {
            let kind = [Kind::Playlist, Kind::Albums, Kind::Artists][r.get::<_, usize>(0)?];
            let artists: String = r.get(4)?;
            let item = Item {
                uri: Some(r.get(2)?),
                title: r.get(3)?,
                artists: serde_json::from_str(&artists).unwrap_or_default(),
                duration_sec: r.get(5)?,
                ..Item::default()
            };
            Ok((kind, item))
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Something shown that the Library does not have.
    fn seen(&self, uri: &str) -> Result<Option<(Kind, Item)>> {
        let kind = match uri.split(':').nth(1) {
            Some("album") => Kind::Albums,
            Some("artist") => Kind::Artists,
            _ => Kind::Playlist,
        };
        let row = self.db().query_row(
            "SELECT title, artists_json, duration_sec FROM spotify_seen WHERE uri = ?1",
            [uri],
            |r| {
                let artists: String = r.get(1)?;
                Ok(Item {
                    uri: Some(uri.to_string()),
                    title: r.get(0)?,
                    artists: serde_json::from_str(&artists).unwrap_or_default(),
                    duration_sec: r.get(2)?,
                    ..Item::default()
                })
            },
        );
        Ok(row.optional()?.map(|item| (kind, item)))
    }

    /// Remembers the names of songs, Albums and Artists that are about to be shown.
    pub fn remember_seen<'a>(
        &self,
        entries: impl IntoIterator<Item = (&'a str, &'a str, &'a [String], u32)>,
    ) -> Result<()> {
        let mut db = self.db();
        let tx = db.transaction()?;
        for (uri, title, artists, duration_sec) in entries {
            tx.execute(
                "INSERT OR REPLACE INTO spotify_seen VALUES (?1, ?2, ?3, ?4, ?5)",
                params![uri, title, artists_json(artists), duration_sec, now()],
            )?;
        }
        tx.execute(
            "DELETE FROM spotify_seen WHERE uri NOT IN
             (SELECT uri FROM spotify_seen ORDER BY seen_at DESC LIMIT ?1)",
            [MOST_SEEN],
        )?;
        tx.commit()?;
        Ok(())
    }

    /// Kumo's own copy of a playlist of Spotify's, unless the user deleted it.
    pub fn copy_of(&self, address: &str) -> Result<Option<String>> {
        let copy = self.db().query_row(
            "SELECT playlist_id FROM spotify_lists
             WHERE address = ?1 AND playlist_id IN (SELECT id FROM playlists)",
            [address],
            |r| r.get(0),
        );
        Ok(copy.optional()?)
    }

    /// Whether an Album, an Artist or a playlist of Spotify's is in the Library.
    pub fn has_from_spotify(&self, uri: &str) -> Result<bool> {
        if uri.starts_with("spotify:playlist:") {
            return Ok(self.copy_of(uri)?.is_some());
        }
        Ok(self.db().query_row(
            "SELECT EXISTS (
                SELECT 1 FROM spotify_placed WHERE uri = ?1
                AND (kumo_id IN (SELECT browse_id FROM saved_albums)
                     OR kumo_id IN (SELECT channel_id FROM followed_artists)))",
            [uri],
            |r| r.get(0),
        )?)
    }

    /// Forgets the pages made for a Spotify account.
    pub fn forget_spotify_pages(&self) -> Result<()> {
        self.db()
            .execute("DELETE FROM catalog_cache WHERE key LIKE '%:spotify:%'", [])?;
        Ok(())
    }

    /// What an address of Spotify's was matched with.
    pub fn match_of(&self, uri: &str) -> Result<Option<Track>> {
        let json: Option<String> = self
            .db()
            .query_row(
                "SELECT track_json FROM spotify_matches WHERE uri = ?1",
                [uri],
                |r| r.get(0),
            )
            .optional()?;
        Ok(json.and_then(|json| serde_json::from_str(&json).ok()))
    }

    /// Remembers the Catalog's copy, and puts it where Spotify's address stood: the same
    /// place in every playlist, in the history and among the downloads.
    fn settled(&self, uri: &str, track: &Track) -> Result<()> {
        let json = serde_json::to_string(track)
            .map_err(|e| AppError::new(Code::Internal, e.to_string()))?;
        let id = &track.video_id;
        let mut db = self.db();
        let tx = db.transaction()?;
        tx.execute(
            "INSERT OR REPLACE INTO spotify_matches VALUES (?1, ?2)",
            params![uri, json],
        )?;
        let held = |table: &str| -> Result<bool> {
            let found = format!("SELECT EXISTS (SELECT 1 FROM {table} WHERE video_id = ?1)");
            Ok(tx.query_row(&found, [uri], |r| r.get(0))?)
        };
        if held("tracks")? {
            save_track(&tx, track)?;
        }
        if held("history_tracks")? {
            tx.execute(
                "INSERT OR IGNORE INTO history_tracks
                 SELECT ?2, title, artists_json, artist_id, album_browse_id, album_title,
                        duration_sec, thumbnail_url, explicit
                 FROM history_tracks WHERE video_id = ?1",
                params![uri, id],
            )?;
        }
        tx.execute(
            "UPDATE downloads SET track_json = ?2 WHERE video_id = ?1",
            params![uri, json],
        )?;
        for (table, column) in [
            ("playlist_tracks", "video_id"),
            ("plays", "video_id"),
            ("saved_albums", "browse_id"),
            ("followed_artists", "channel_id"),
            ("blocks", "id"),
            ("untaught", "id"),
            ("lyrics", "video_id"),
            ("downloads", "video_id"),
            ("download_keeps", "video_id"),
        ] {
            tx.execute(
                &format!("UPDATE OR IGNORE {table} SET {column} = ?2 WHERE {column} = ?1"),
                params![uri, id],
            )?;
            // Where the Catalog's copy already was.
            tx.execute(&format!("DELETE FROM {table} WHERE {column} = ?1"), [uri])?;
        }
        for table in ["tracks", "history_tracks"] {
            tx.execute(&format!("DELETE FROM {table} WHERE video_id = ?1"), [uri])?;
        }
        tx.execute(
            "UPDATE spotify_placed SET kumo_id = ?2 WHERE kumo_id = ?1",
            params![uri, id],
        )?;
        // A Queue may still play it by its old id.
        tx.execute(
            "INSERT OR REPLACE INTO sources VALUES (?1, ?2)",
            params![uri, id],
        )?;
        tx.commit()?;
        Ok(())
    }

    /// Brings one list of `read` in, all at once. Returns how much of the Library changed.
    fn place(&self, read: &Library, at: usize, source: &Source) -> Result<usize> {
        let list = &read.lists[at];
        let mut order: Vec<(usize, &Item, &str)> = Vec::new();
        for item in &read.items {
            let Some(uri) = &item.uri else { continue };
            let places = item.places.iter().filter(|p| p.list == at);
            order.extend(places.map(|p| (p.at, item, uri.as_str())));
        }
        order.sort_unstable_by_key(|(at, ..)| *at);
        let mut changes = 0;
        let mut db = self.db();
        let tx = db.transaction()?;
        let playlist = match list.kind {
            Kind::Playlist => target(&tx, &list.name, source)?,
            _ => Some(LIKED_ID.to_string()),
        };
        // The user deleted it.
        let Some(playlist) = playlist else {
            return Ok(0);
        };
        let time = now();
        for (at, item, uri) in &order {
            let new = tx.execute(
                "INSERT OR IGNORE INTO spotify_placed VALUES (?1, ?2, ?2)",
                params![source.address, uri],
            )?;
            if new == 0 {
                continue;
            }
            let track = shown(item, uri);
            let id = &track.video_id;
            // The Library shows the newest first; this keeps Spotify's order.
            let time = time - *at as i64;
            changes += match list.kind {
                Kind::Albums => tx.execute(
                    "INSERT OR IGNORE INTO saved_albums VALUES (?1, ?2, ?3, NULL, ?4, 'album', ?5)",
                    params![
                        id,
                        track.title,
                        artists_json(&track.artists),
                        track.thumbnail_url,
                        time
                    ],
                )?,
                Kind::Artists => tx.execute(
                    "INSERT OR IGNORE INTO followed_artists VALUES (?1, ?2, ?3, ?4)",
                    params![id, track.title, track.thumbnail_url, time],
                )?,
                Kind::Liked | Kind::Playlist => {
                    save_track(&tx, &track)?;
                    usize::from(append(&tx, &playlist, id)?)
                }
            };
            tx.execute(
                "UPDATE spotify_placed SET kumo_id = ?3 WHERE address = ?1 AND uri = ?2",
                params![source.address, uri, id],
            )?;
        }
        tx.commit()?;
        drop(db);
        if source.follows {
            let there = order.iter().map(|(_, _, uri)| uri.to_string());
            changes += self.take_out(&source.address, &there.collect())?;
        }
        Ok(changes)
    }

    /// Takes what is no longer in Spotify's list out of Kumo's, as far as syncing put it there.
    fn take_out(&self, address: &str, there: &HashSet<String>) -> Result<usize> {
        let playlist = self.db().query_row(
            "SELECT playlist_id FROM spotify_lists WHERE address = ?1",
            [address],
            |r| r.get::<_, String>(0),
        );
        let Some(playlist) = playlist.optional()? else {
            return Ok(0);
        };
        let placed: Vec<(String, String)> = {
            let db = self.db();
            let mut statement =
                db.prepare("SELECT uri, kumo_id FROM spotify_placed WHERE address = ?1")?;
            let rows = statement.query_map([address], |r| Ok((r.get(0)?, r.get(1)?)))?;
            rows.collect::<rusqlite::Result<_>>()?
        };
        // Two songs of Spotify's can be one of the Catalog's.
        let (kept, gone): (Vec<_>, Vec<_>) = placed.iter().partition(|(u, _)| there.contains(u));
        let kept: HashSet<&str> = kept.iter().map(|(_, id)| id.as_str()).collect();
        let mut removed = 0;
        for (uri, id) in gone {
            if !kept.contains(id.as_str()) {
                match self.remove_track(&playlist, id) {
                    Ok(()) => removed += 1,
                    // The user deleted the playlist.
                    Err(e) if e.code == Code::NotFound => {}
                    Err(e) => return Err(e),
                }
            }
            self.db().execute(
                "DELETE FROM spotify_placed WHERE address = ?1 AND uri = ?2",
                params![address, uri],
            )?;
        }
        Ok(removed)
    }
}

#[cfg(test)]
#[path = "sync_tests.rs"]
mod tests;
