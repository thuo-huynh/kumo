//! Listening history. `History::record` is the only way a listen is written, which
//! makes it the one place a Private session has to block.

use std::sync::Mutex;

use rusqlite::params;
use serde::{Deserialize, Serialize};

use crate::error::{AppError, Code, Result};
use crate::library::{now, track_from, LibraryRepo};
use crate::model::Track;
use crate::origin::{is_music, Origin};

/// Schema step. The Tracks are copied here because the Library drops the ones it no
/// longer holds.
pub const SCHEMA: &str = "
    CREATE TABLE history_tracks (
        video_id TEXT PRIMARY KEY, title TEXT NOT NULL, artists_json TEXT NOT NULL,
        artist_id TEXT, album_browse_id TEXT, album_title TEXT,
        duration_sec INTEGER NOT NULL, thumbnail_url TEXT, explicit INTEGER NOT NULL);
    CREATE TABLE plays (
        started_at INTEGER NOT NULL, video_id TEXT NOT NULL REFERENCES history_tracks(video_id),
        listened_sec INTEGER NOT NULL, finished INTEGER NOT NULL, counted INTEGER NOT NULL,
        PRIMARY KEY (started_at, video_id));
    CREATE INDEX plays_video ON plays (video_id);";

/// A listen longer than this counts whatever the Track's length.
const COUNTS_AFTER_SEC: u32 = 4 * 60;

/// One listen, finished or not. Sent again with the same start as it goes on.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Play {
    pub track: Track,
    /// Milliseconds since 1970.
    pub started_at: i64,
    pub listened_sec: u32,
    /// The Track played to its end; neither this nor counted means it was skipped.
    pub finished: bool,
}

/// More than half of the Track, or four minutes.
pub(crate) fn counts(listened_sec: u32, duration_sec: u32) -> bool {
    listened_sec >= COUNTS_AFTER_SEC
        || (duration_sec > 0 && u64::from(listened_sec) * 2 > u64::from(duration_sec))
}

#[derive(Default)]
struct Private {
    on: bool,
    /// When the last Private session ended.
    ended_at: i64,
}

/// A Private session lasts until it is turned off or Kumo is closed.
#[derive(Default)]
pub struct History {
    private: Mutex<Private>,
}

impl History {
    fn private(&self) -> std::sync::MutexGuard<'_, Private> {
        self.private.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn is_private(&self) -> bool {
        self.private().on
    }

    pub fn set_private(&self, on: bool) {
        let mut private = self.private();
        if private.on && !on {
            private.ended_at = now();
        }
        private.on = on;
    }

    /// Writes nothing for a listen any part of which was in a Private session, and says
    /// whether it was written.
    /// Spoken words and radio stations are not music, so they teach no taste, are in no
    /// list or statistic, and are not scrobbled.
    pub fn record(&self, library: &LibraryRepo, play: &Play) -> Result<bool> {
        if !is_music(&play.track.video_id) {
            return Ok(false);
        }
        let private = self.private();
        if private.on || play.started_at <= private.ended_at {
            return Ok(false);
        }
        write(library, play)?;
        Ok(true)
    }
}

impl History {
    /// Remembers a search, unless a Private session is on.
    pub fn searched(&self, library: &LibraryRepo, query: &str) -> Result<()> {
        let query = query.trim();
        let private = self.private();
        if private.on || query.is_empty() || query.chars().count() > 200 {
            return Ok(());
        }
        let db = library.db();
        // Replacing gives a new rowid, which tells apart two in the same millisecond.
        db.execute(
            "INSERT OR REPLACE INTO searches VALUES (?1, ?2)",
            params![query, now()],
        )?;
        db.execute(
            "DELETE FROM searches WHERE query NOT IN
                (SELECT query FROM searches ORDER BY at DESC, rowid DESC LIMIT ?1)",
            [MOST_SEARCHES],
        )?;
        Ok(())
    }
}

fn write(library: &LibraryRepo, play: &Play) -> Result<()> {
    let t = &play.track;
    if t.video_id.is_empty() {
        return Err(AppError::new(Code::InvalidInput, "Track has no videoId"));
    }
    let mut db = library.db();
    let tx = db.transaction()?;
    tx.execute(
        "INSERT OR REPLACE INTO history_tracks VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            t.video_id,
            t.title,
            serde_json::to_string(&t.artists).unwrap_or_else(|_| "[]".into()),
            t.artist_id,
            t.album.as_ref().and_then(|a| a.browse_id.clone()),
            t.album.as_ref().map(|a| a.title.clone()),
            t.duration_sec,
            t.thumbnail_url,
            t.explicit
        ],
    )?;
    tx.execute(
        "INSERT INTO plays VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT(started_at, video_id) DO UPDATE SET
            listened_sec = MAX(excluded.listened_sec, listened_sec),
            finished = MAX(excluded.finished, finished),
            counted = MAX(excluded.counted, counted)",
        params![
            play.started_at,
            t.video_id,
            play.listened_sec,
            play.finished,
            counts(play.listened_sec, t.duration_sec)
        ],
    )?;
    tx.commit()?;
    Ok(())
}

/// Schema step: what was searched for.
pub const SEARCHES: &str = "CREATE TABLE searches (query TEXT PRIMARY KEY, at INTEGER NOT NULL);";
const MOST_SEARCHES: u32 = 12;

const PAGE: usize = 100;

/// Where the listens of a page may come from.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Source {
    Youtube,
    Local,
    /// Known only by name: brought in from another service.
    Imported,
}

impl Source {
    fn has(self, origin: Origin) -> bool {
        match self {
            Source::Youtube => origin == Origin::Youtube,
            Source::Local => origin == Origin::Local,
            Source::Imported => matches!(origin, Origin::Heard | Origin::Spotify),
        }
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PageOf {
    /// The start and the Track of the last listen of the page before.
    pub before: Option<(i64, String)>,
    pub query: String,
    pub source: Option<Source>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub track: Track,
    pub started_at: i64,
    pub listened_sec: u32,
}

/// One recorded listen.
#[derive(Debug, Clone)]
pub struct Listen {
    pub track: Track,
    pub started_at: i64,
    pub listened_sec: u32,
    pub counted: bool,
}

impl LibraryRepo {
    /// The listens that started in `from..to`, oldest first.
    pub fn listens(&self, from: Option<i64>, to: Option<i64>) -> Result<Vec<Listen>> {
        let db = self.db();
        let mut statement = db.prepare(
            "SELECT t.*, p.started_at, p.listened_sec, p.counted
             FROM plays p JOIN history_tracks t ON t.video_id = p.video_id
             WHERE p.started_at >= ?1 AND p.started_at < ?2 ORDER BY p.started_at",
        )?;
        let rows = statement
            .query_map(
                params![from.unwrap_or(i64::MIN), to.unwrap_or(i64::MAX)],
                |r| {
                    Ok(Listen {
                        track: track_from(r)?,
                        started_at: r.get("started_at")?,
                        listened_sec: r.get("listened_sec")?,
                        counted: r.get("counted")?,
                    })
                },
            )?
            .collect::<rusqlite::Result<_>>()?;
        Ok(rows)
    }

    /// One page of the history, the latest first, starting after `before`.
    pub fn history_page(&self, asked: &PageOf) -> Result<Vec<Entry>> {
        let words: Vec<String> = asked
            .query
            .to_lowercase()
            .split_whitespace()
            .map(str::to_owned)
            .collect();
        let (at, id) = asked.before.clone().unwrap_or((i64::MAX, String::new()));
        let db = self.db();
        let mut statement = db.prepare(
            "SELECT t.*, p.started_at, p.listened_sec
             FROM plays p JOIN history_tracks t ON t.video_id = p.video_id
             WHERE (p.started_at, p.video_id) < (?1, ?2)
             ORDER BY p.started_at DESC, p.video_id DESC",
        )?;
        let mut rows = statement.query(params![at, id])?;
        let mut page = Vec::new();
        // SQLite folds the case of ASCII only, so the words are looked for here.
        while let Some(row) = rows.next()? {
            let track = track_from(row)?;
            let origin = Origin::of(&track.video_id);
            if asked.source.is_some_and(|s| !s.has(origin)) {
                continue;
            }
            if !words.is_empty() {
                let album = track.album.as_ref().map_or("", |a| a.title.as_str());
                let text = format!("{} {} {album}", track.title, track.artists.join(" "));
                let text = text.to_lowercase();
                if !words.iter().all(|w| text.contains(w.as_str())) {
                    continue;
                }
            }
            page.push(Entry {
                track,
                started_at: row.get("started_at")?,
                listened_sec: row.get("listened_sec")?,
            });
            if page.len() == PAGE {
                break;
            }
        }
        Ok(page)
    }

    /// What was searched for, the latest first.
    pub fn searches(&self) -> Result<Vec<String>> {
        let db = self.db();
        let mut statement =
            db.prepare("SELECT query FROM searches ORDER BY at DESC, rowid DESC")?;
        let found = statement
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(found)
    }

    /// Forgets one search, or all of them.
    pub fn forget_search(&self, query: Option<&str>) -> Result<()> {
        self.db().execute(
            "DELETE FROM searches WHERE ?1 IS NULL OR query = ?1",
            [query],
        )?;
        Ok(())
    }

    /// Deletes the listens that started in `from..to`; an open end has no limit.
    pub fn clear_history(&self, from: Option<i64>, to: Option<i64>) -> Result<()> {
        let mut db = self.db();
        let tx = db.transaction()?;
        tx.execute(
            "DELETE FROM plays WHERE started_at >= ?1 AND started_at < ?2",
            params![from.unwrap_or(i64::MIN), to.unwrap_or(i64::MAX)],
        )?;
        tx.execute(
            "DELETE FROM history_tracks WHERE video_id NOT IN (SELECT video_id FROM plays)",
            [],
        )?;
        tx.commit()?;
        Ok(())
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn repo() -> (tempfile::TempDir, LibraryRepo) {
        let dir = tempfile::tempdir().unwrap();
        let repo = LibraryRepo::open(&dir.path().join("kumo.db")).unwrap();
        (dir, repo)
    }

    pub(crate) fn track(id: &str, artist: &str) -> Track {
        Track {
            video_id: id.into(),
            title: format!("Title {id}"),
            artists: vec![artist.into()],
            artist_id: Some(format!("UC{artist}")),
            album: None,
            duration_sec: 200,
            thumbnail_url: None,
            explicit: false,
        }
    }

    fn play(started_at: i64, listened_sec: u32) -> Play {
        Play {
            track: track("a", "A"),
            started_at,
            listened_sec,
            finished: false,
        }
    }

    /// (started_at, listened_sec, finished, counted)
    fn rows(repo: &LibraryRepo) -> Vec<(i64, u32, bool, bool)> {
        let db = repo.db();
        let mut statement = db
            .prepare("SELECT started_at, listened_sec, finished, counted FROM plays ORDER BY 1")
            .unwrap();
        let rows = statement
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        rows
    }

    #[test]
    fn a_listen_counts_past_half_or_four_minutes() {
        assert!(!counts(100, 200));
        assert!(counts(101, 200));
        assert!(counts(240, 3600));
        assert!(!counts(239, 3600));
        assert!(!counts(30, 0));
    }

    #[test]
    fn a_listen_sent_twice_is_one_row() {
        let (_dir, repo) = repo();
        let history = History::default();
        history.record(&repo, &play(1, 101)).unwrap();
        history
            .record(
                &repo,
                &Play {
                    finished: true,
                    ..play(1, 190)
                },
            )
            .unwrap();
        assert_eq!(rows(&repo), [(1, 190, true, true)]);
    }

    #[test]
    fn a_private_session_writes_nothing() {
        let (_dir, repo) = repo();
        let history = History::default();
        let before = now() - 1000;
        history.set_private(true);
        assert!(history.is_private());
        history.record(&repo, &play(now(), 150)).unwrap();
        history.set_private(false);
        // Started before or during the session, finished after it.
        history.record(&repo, &play(before, 150)).unwrap();
        assert!(rows(&repo).is_empty());
        history.record(&repo, &play(now() + 1000, 150)).unwrap();
        assert_eq!(rows(&repo).len(), 1);
    }

    #[test]
    fn pages_go_back_in_time_and_find_words_and_sources() {
        let (_dir, repo) = repo();
        let history = History::default();
        for at in 1..=150 {
            // Two at each moment, as an imported history may have.
            for id in ["a", "local:b"] {
                let play = Play {
                    track: track(id, if id == "a" { "Đen Vâu" } else { "B" }),
                    ..play(at, 150)
                };
                history.record(&repo, &play).unwrap();
            }
        }
        let mut asked = PageOf::default();
        let mut seen = Vec::new();
        loop {
            let page = repo.history_page(&asked).unwrap();
            let Some(last) = page.last() else { break };
            asked.before = Some((last.started_at, last.track.video_id.clone()));
            seen.extend(page.into_iter().map(|e| (e.started_at, e.track.video_id)));
        }
        assert_eq!(seen.len(), 300);
        assert!(seen.windows(2).all(|w| w[0] > w[1]));

        let count = |query: &str, source| {
            let asked = PageOf {
                query: query.into(),
                source,
                before: Some((20, String::new())),
            };
            repo.history_page(&asked).unwrap().len()
        };
        assert_eq!(count("vâu ĐEN", None), 19);
        assert_eq!(count("", Some(Source::Local)), 19);
        assert_eq!(count("đen", Some(Source::Local)), 0);
    }

    #[test]
    fn searches_are_kept_latest_first_and_not_in_a_private_session() {
        let (_dir, repo) = repo();
        let history = History::default();
        for i in 0..20 {
            history.searched(&repo, &format!("q{i}")).unwrap();
        }
        history.searched(&repo, " q10 ").unwrap();
        history.set_private(true);
        history.searched(&repo, "secret").unwrap();
        let found = repo.searches().unwrap();
        assert_eq!(found.len(), MOST_SEARCHES as usize);
        assert_eq!(found[..2], ["q10", "q19"]);
        repo.forget_search(Some("q10")).unwrap();
        assert_eq!(repo.searches().unwrap()[0], "q19");
        repo.forget_search(None).unwrap();
        assert!(repo.searches().unwrap().is_empty());
    }

    #[test]
    fn only_music_is_written() {
        let (_dir, repo) = repo();
        for id in ["pod:1", "book:1", "radio:1", "local:1"] {
            let play = Play {
                track: track(id, "A"),
                ..play(1, 150)
            };
            let written = History::default().record(&repo, &play).unwrap();
            assert_eq!(written, id == "local:1", "{id}");
        }
        assert_eq!(rows(&repo).len(), 1);
    }

    #[test]
    fn clears_a_range_or_everything_and_survives_the_library_dropping_a_track() {
        let (_dir, repo) = repo();
        let history = History::default();
        repo.toggle_liked(&track("a", "A")).unwrap();
        for at in [10, 20, 30] {
            history.record(&repo, &play(at, 5)).unwrap();
        }
        repo.toggle_liked(&track("a", "A")).unwrap();
        repo.clear_history(Some(20), Some(30)).unwrap();
        assert_eq!(
            rows(&repo).iter().map(|r| r.0).collect::<Vec<_>>(),
            [10, 30]
        );
        repo.clear_history(None, None).unwrap();
        assert!(rows(&repo).is_empty());
        let left: u32 = repo
            .db()
            .query_row("SELECT COUNT(*) FROM history_tracks", [], |r| r.get(0))
            .unwrap();
        assert_eq!(left, 0);
    }

    #[test]
    fn a_backup_carries_the_history() {
        let (dir, repo) = repo();
        History::default().record(&repo, &play(1, 150)).unwrap();
        let copy = dir.path().join("copy.db");
        repo.copy_to(&copy).unwrap();
        repo.clear_history(None, None).unwrap();
        repo.replace_from(&copy).unwrap();
        assert_eq!(rows(&repo).len(), 1);
    }
}
