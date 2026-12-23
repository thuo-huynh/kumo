//! Brings the account's library into Kumo's by itself. What was brought in is written down,
//! so what the user takes out of Kumo stays out. Playlists of other people follow theirs;
//! everything else is only ever added to.

use std::collections::HashSet;
use std::time::Duration;

use rusqlite::{params, Connection, OptionalExtension};

use super::account::{Library, Source};
use super::Kind;
use crate::error::{AppError, Code, Result};
use crate::import::{settle, settle_named, Item, Songs};
use crate::library::{append, artists_json, now, save_track, LibraryRepo, LIKED_ID};
use crate::model::Track;

/// Schema step: what syncing put where, and what the Catalog did not have.
pub const SCHEMA: &str = "
    CREATE TABLE spotify_lists (address TEXT PRIMARY KEY, playlist_id TEXT NOT NULL);
    CREATE TABLE spotify_placed (
        address TEXT NOT NULL, uri TEXT NOT NULL, kumo_id TEXT NOT NULL,
        PRIMARY KEY (address, uri));
    CREATE TABLE spotify_missing (uri TEXT PRIMARY KEY, looked_at INTEGER NOT NULL);";

/// What the Catalog does not have is looked for again after this long.
const LOOK_AGAIN_MS: i64 = 14 * 24 * 60 * 60 * 1000;
/// How many additions to gather before the Library is shown anew.
const AT_ONCE: usize = 25;

/// How a sync tells what it does, and whether it should go on.
pub trait Watch: Send + Sync {
    fn progress(&self, done: usize, total: usize);
    /// The Library has something new to show.
    fn changed(&self);
    /// False once the user signed out.
    fn wanted(&self) -> bool;
}

/// Puts everything in `read` where it belongs, matching what is not known yet with `pace`
/// between two searches. A network failure ends it; the next sync carries on from there.
pub async fn run(
    library: &LibraryRepo,
    songs: &dyn Songs,
    mut read: Library,
    pace: Duration,
    watch: &dyn Watch,
) -> Result<()> {
    library.recall_matches(&mut read.items)?;
    let missing = library.recently_missing()?;
    let waiting = |item: &Item| {
        item.choice.is_none() && !item.uri.as_ref().is_some_and(|uri| missing.contains(uri))
    };
    let total = read.items.iter().filter(|item| waiting(item)).count();
    let mut done = 0;
    let mut tried = HashSet::new();
    watch.progress(done, total);

    for (at, (list, source)) in read.lists.iter().zip(&read.sources).enumerate() {
        let mut order: Vec<(usize, usize)> = Vec::new();
        for (index, item) in read.items.iter().enumerate() {
            let places = item.places.iter().filter(|p| p.list == at);
            order.extend(places.map(|p| (p.at, index)));
        }
        order.sort_unstable();
        let placed = library.placed(&source.address)?;
        let mut fresh = 0;
        for (_, index) in &order {
            if !watch.wanted() {
                return Ok(());
            }
            let item = &mut read.items[*index];
            let Some(uri) = item.uri.clone() else {
                continue;
            };
            // Once is enough for one that several lists have.
            if waiting(item) && tried.insert(uri.clone()) {
                tokio::time::sleep(pace).await;
                let found = match list.kind {
                    Kind::Albums | Kind::Artists => settle_named(songs, item, list.kind).await,
                    _ => settle(songs, item).await,
                };
                match found {
                    Ok(()) => library.remember(&uri, item)?,
                    Err(e) if e.code == Code::Network => return Err(e),
                    // Left for the next sync.
                    Err(e) => tracing::info!("not matched with the Catalog: {e}"),
                }
                done += 1;
                watch.progress(done.min(total), total);
            }
            let track = item.choice.and_then(|c| item.candidates.get(c));
            if let Some(track) = track.filter(|_| !placed.contains(&uri)) {
                fresh += usize::from(library.place(list.kind, &list.name, source, &uri, track)?);
                if fresh == AT_ONCE {
                    fresh = 0;
                    watch.changed();
                }
            }
        }
        let mut removed = 0;
        if source.follows {
            let there = order.iter().filter_map(|(_, i)| read.items[*i].uri.clone());
            removed = library.take_out(&source.address, &there.collect())?;
        }
        if fresh + removed > 0 {
            watch.changed();
        }
    }
    Ok(())
}

/// The playlist a list goes to. `None` when the user deleted it.
fn target(db: &Connection, name: &str, address: &str) -> Result<Option<String>> {
    let known: Option<String> = db
        .query_row(
            "SELECT playlist_id FROM spotify_lists WHERE address = ?1",
            [address],
            |r| r.get(0),
        )
        .optional()?;
    if let Some(id) = known {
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
        "INSERT INTO spotify_lists VALUES (?1, ?2)",
        params![address, id],
    )?;
    Ok(Some(id))
}

impl LibraryRepo {
    fn recently_missing(&self) -> Result<HashSet<String>> {
        let db = self.db();
        let mut statement = db.prepare("SELECT uri FROM spotify_missing WHERE looked_at > ?1")?;
        let uris = statement
            .query_map([now() - LOOK_AGAIN_MS], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(uris)
    }

    fn placed(&self, address: &str) -> Result<HashSet<String>> {
        let db = self.db();
        let mut statement = db.prepare("SELECT uri FROM spotify_placed WHERE address = ?1")?;
        let uris = statement
            .query_map([address], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(uris)
    }

    /// Keeps what an entry was matched with, or that there was nothing.
    fn remember(&self, uri: &str, item: &Item) -> Result<()> {
        let Some(track) = item.choice.and_then(|c| item.candidates.get(c)) else {
            self.db().execute(
                "INSERT OR REPLACE INTO spotify_missing VALUES (?1, ?2)",
                params![uri, now()],
            )?;
            return Ok(());
        };
        let json = serde_json::to_string(track)
            .map_err(|e| AppError::new(Code::Internal, e.to_string()))?;
        self.db().execute(
            "INSERT OR REPLACE INTO spotify_matches VALUES (?1, ?2)",
            params![uri, json],
        )?;
        Ok(())
    }

    /// Adds one entry where its list goes. Returns whether the Library changed.
    fn place(
        &self,
        kind: Kind,
        name: &str,
        source: &Source,
        uri: &str,
        track: &Track,
    ) -> Result<bool> {
        let mut db = self.db();
        let tx = db.transaction()?;
        let id = &track.video_id;
        let added =
            match kind {
                Kind::Albums => tx.execute(
                    "INSERT OR IGNORE INTO saved_albums VALUES (?1, ?2, ?3, NULL, ?4, 'album', ?5)",
                    params![
                        id,
                        track.title,
                        artists_json(&track.artists),
                        track.thumbnail_url,
                        now()
                    ],
                )? > 0,
                Kind::Artists => {
                    tx.execute(
                        "INSERT OR IGNORE INTO followed_artists VALUES (?1, ?2, ?3, ?4)",
                        params![id, track.title, track.thumbnail_url, now()],
                    )? > 0
                }
                Kind::Liked | Kind::Playlist => {
                    let playlist = match kind {
                        Kind::Liked => Some(LIKED_ID.to_string()),
                        _ => target(&tx, name, &source.address)?,
                    };
                    let Some(playlist) = playlist else {
                        return Ok(false);
                    };
                    save_track(&tx, track)?;
                    append(&tx, &playlist, id)?
                }
            };
        tx.execute(
            "INSERT OR REPLACE INTO spotify_placed VALUES (?1, ?2, ?3)",
            params![source.address, uri, id],
        )?;
        tx.commit()?;
        Ok(added)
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
