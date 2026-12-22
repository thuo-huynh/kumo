//! What the listener likes, learned from the Listening history, Likes and blocks. It is
//! worked out on this computer each time and never sent anywhere. A Private session writes
//! no history, so it teaches nothing.

use std::collections::{HashMap, HashSet};

use chrono::{DateTime, TimeZone, Timelike};
use rusqlite::{params, OptionalExtension};

use crate::error::Result;
use crate::library::{now, Block, LibraryRepo};
use crate::model::Track;
use crate::smart_lists::part_of_day;

/// Schema step: when the learned taste was last reset.
pub const SCHEMA: &str = "
    CREATE TABLE taste_reset (id INTEGER PRIMARY KEY CHECK (id = 1), at INTEGER NOT NULL);";

/// Schema step: Likes and blocks made during a Private session.
pub const UNTAUGHT_SCHEMA: &str = "
    CREATE TABLE untaught (kind TEXT NOT NULL, id TEXT NOT NULL, PRIMARY KEY (kind, id));";

/// How many places a Track can move up or down the source's order.
const REACH: f64 = 10.0;

impl LibraryRepo {
    /// Forgets what was learned so far; the history itself is kept.
    pub fn reset_taste(&self) -> Result<()> {
        self.db()
            .execute("INSERT OR REPLACE INTO taste_reset VALUES (1, ?1)", [now()])?;
        Ok(())
    }

    /// Records whether the Like or block just made on a Track may teach the taste.
    pub fn teach_taste(&self, kind: &str, video_id: &str, private: bool) -> Result<()> {
        let sql = if private {
            "INSERT OR IGNORE INTO untaught VALUES (?1, ?2)"
        } else {
            "DELETE FROM untaught WHERE kind = ?1 AND id = ?2"
        };
        self.db().execute(sql, params![kind, video_id])?;
        Ok(())
    }

    pub(crate) fn taste_since(&self) -> Result<i64> {
        Ok(self
            .db()
            .query_row("SELECT at FROM taste_reset", [], |r| r.get(0))
            .optional()?
            .unwrap_or(i64::MIN))
    }
}

#[derive(Debug, Default)]
pub struct Taste {
    pub tracks: HashMap<String, f64>,
    /// By the first Artist's name, lowercased.
    pub artists: HashMap<String, f64>,
}

pub fn artist_name(json_or_name: &str) -> String {
    json_or_name.to_lowercase()
}

fn first_artist(json: &str) -> Option<String> {
    let names: Vec<String> = serde_json::from_str(json).ok()?;
    names.first().map(|n| artist_name(n))
}

impl Taste {
    fn add(&mut self, video_id: String, artist: Option<String>, track: f64, by: f64) {
        *self.tracks.entry(video_id).or_default() += track;
        if let Some(artist) = artist {
            *self.artists.entry(artist).or_default() += by;
        }
    }

    pub fn learn<Tz: TimeZone>(
        library: &LibraryRepo,
        blocks: &[Block],
        at: DateTime<Tz>,
    ) -> Result<Self> {
        let since = library.taste_since()?;
        let part = part_of_day(at.hour());
        let zone = at.timezone();
        let mut taste = Self::default();
        let db = library.db();

        let mut plays = db.prepare(
            "SELECT p.video_id, t.artists_json, p.started_at, p.finished OR p.counted
             FROM plays p JOIN history_tracks t ON t.video_id = p.video_id
             WHERE p.started_at > ?1",
        )?;
        let mut rows = plays.query([since])?;
        while let Some(row) = rows.next()? {
            let started: i64 = row.get(2)?;
            let heard: bool = row.get(3)?;
            // What is listened to at this time of day says more about what to play now.
            let same_hours = zone
                .timestamp_millis_opt(started)
                .single()
                .is_some_and(|d| part_of_day(d.hour()) == part);
            let value = if heard { 1.0 } else { -1.0 } * if same_hours { 1.5 } else { 1.0 };
            taste.add(
                row.get(0)?,
                first_artist(&row.get::<_, String>(1)?),
                value,
                value,
            );
        }

        let mut liked = db.prepare(
            "SELECT t.video_id, t.artists_json FROM playlist_tracks p
             JOIN tracks t ON t.video_id = p.video_id
             WHERE p.playlist_id = 'liked' AND p.added_at > ?1
             AND t.video_id NOT IN (SELECT id FROM untaught WHERE kind = 'like')",
        )?;
        let mut rows = liked.query([since])?;
        while let Some(row) = rows.next()? {
            taste.add(
                row.get(0)?,
                first_artist(&row.get::<_, String>(1)?),
                3.0,
                1.0,
            );
        }

        // A blocked Track counts against its Artist; a Snooze is only a rest.
        let mut artist_of = db.prepare(
            "SELECT artists_json FROM history_tracks WHERE video_id = ?1
             UNION ALL SELECT artists_json FROM tracks WHERE video_id = ?1",
        )?;
        for block in blocks
            .iter()
            .filter(|b| b.kind == "track" && b.until.is_none())
        {
            let untaught: bool = db.query_row(
                "SELECT EXISTS (SELECT 1 FROM untaught WHERE kind = 'block' AND id = ?1)",
                params![block.id],
                |r| r.get(0),
            )?;
            if untaught {
                continue;
            }
            let json: Option<String> = artist_of
                .query_row(params![block.id], |r| r.get(0))
                .optional()?;
            if let Some(artist) = json.as_deref().and_then(first_artist) {
                *taste.artists.entry(artist).or_default() -= 2.0;
            }
        }
        Ok(taste)
    }

    /// Between -1 and 1.
    fn score(&self, track: &Track) -> f64 {
        let artist = track
            .artists
            .first()
            .and_then(|a| self.artists.get(&artist_name(a)))
            .copied()
            .unwrap_or(0.0);
        let sum = self.tracks.get(&track.video_id).copied().unwrap_or(0.0) + 0.5 * artist;
        sum / (1.0 + sum.abs())
    }

    /// The source's order, with what suits the listener moved up and what does not down.
    pub fn rank(&self, tracks: Vec<Track>) -> Vec<Track> {
        let mut keyed: Vec<(f64, Track)> = tracks
            .into_iter()
            .enumerate()
            .map(|(i, t)| (i as f64 - REACH * self.score(&t), t))
            .collect();
        keyed.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut seen = HashSet::new();
        keyed
            .into_iter()
            .map(|(_, t)| t)
            .filter(|t| seen.insert(t.video_id.clone()))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use chrono::{Duration, Utc};

    use super::*;
    use crate::history::tests::{repo, track};
    use crate::history::{History, Play};

    fn play(library: &LibraryRepo, history: &History, id: &str, artist: &str, listened: u32) {
        history
            .record(
                library,
                &Play {
                    track: track(id, artist),
                    started_at: now(),
                    listened_sec: listened,
                    finished: listened >= 200,
                },
            )
            .unwrap();
    }

    fn ranked(library: &LibraryRepo) -> Vec<String> {
        let blocks = library.blocks().unwrap();
        let taste = Taste::learn(library, &blocks, Utc::now() + Duration::seconds(1)).unwrap();
        let from_source = vec![
            track("skipped", "Skip"),
            track("unknown", "New"),
            track("heard", "Fan"),
            track("liked", "Love"),
            track("same-artist", "Fan"),
        ];
        taste
            .rank(from_source)
            .into_iter()
            .map(|t| t.video_id)
            .collect()
    }

    const UNTOUCHED: [&str; 5] = ["skipped", "unknown", "heard", "liked", "same-artist"];

    #[test]
    fn moves_up_what_is_heard_and_liked_and_down_what_is_skipped() {
        let (_dir, library) = repo();
        let history = History::default();
        assert_eq!(ranked(&library), UNTOUCHED);
        for _ in 0..3 {
            play(&library, &history, "heard", "Fan", 200);
            std::thread::sleep(std::time::Duration::from_millis(2));
            play(&library, &history, "skipped", "Skip", 5);
        }
        library.toggle_liked(&track("liked", "Love")).unwrap();
        let order = ranked(&library);
        assert_eq!(order.last().unwrap(), "skipped");
        assert_eq!(order[3], "unknown");
        assert!(order[..3].contains(&"liked".to_string()));
    }

    #[test]
    fn a_blocked_track_counts_against_its_artist() {
        let (_dir, library) = repo();
        play(&library, &History::default(), "bad", "New", 5);
        library.block("track", "bad", "Bad", None).unwrap();
        assert_eq!(ranked(&library).last().unwrap(), "unknown");
    }

    #[test]
    fn a_private_session_teaches_nothing() {
        let (_dir, library) = repo();
        let history = History::default();
        history.set_private(true);
        play(&library, &history, "heard", "Fan", 200);
        play(&library, &history, "skipped", "Skip", 5);
        assert_eq!(ranked(&library), UNTOUCHED);
    }

    #[test]
    fn likes_made_in_a_private_session_teach_nothing() {
        let (_dir, library) = repo();
        library.toggle_liked(&track("liked", "Love")).unwrap();
        library.teach_taste("like", "liked", true).unwrap();
        assert_eq!(ranked(&library), UNTOUCHED);
        library.teach_taste("like", "liked", false).unwrap();
        assert_ne!(ranked(&library), UNTOUCHED);
    }

    #[test]
    fn a_reset_forgets_what_came_before_and_keeps_the_history() {
        let (_dir, library) = repo();
        play(&library, &History::default(), "skipped", "Skip", 5);
        library.toggle_liked(&track("liked", "Love")).unwrap();
        assert_ne!(ranked(&library), UNTOUCHED);
        std::thread::sleep(std::time::Duration::from_millis(2));
        library.reset_taste().unwrap();
        assert_eq!(ranked(&library), UNTOUCHED);
        assert_eq!(library.listens(None, None).unwrap().len(), 1);
    }
}
