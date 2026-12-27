//! Podcasts and audiobooks. Both are a Show with parts to hear in turn, so they share the
//! tables, the page and the place where listening stopped. A part is a Track whose id
//! starts with `pod:` or `book:` (ADR-0019, ADR-0025).

pub mod archive;
pub mod books;
pub mod captions;
pub mod directory;
pub mod feed;
pub mod notes;
pub mod transcript;
pub mod web;

use std::collections::HashMap;

use rusqlite::{params, OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use sha1::{Digest, Sha1};

use transcript::Said;

use crate::error::{AppError, Code, Result};
use crate::library::{now, LibraryRepo};
use crate::model::{AlbumRef, Track};

/// Schema step. A Show that was only looked at is here too, unsaved, so that its parts can
/// be played; those go again after a while.
pub const SCHEMA: &str = "
    CREATE TABLE shows (
        id TEXT PRIMARY KEY, kind TEXT NOT NULL, source TEXT NOT NULL, title TEXT NOT NULL,
        author TEXT NOT NULL, cover TEXT, about TEXT NOT NULL,
        saved_at INTEGER, fetched_at INTEGER NOT NULL);
    CREATE TABLE episodes (
        id TEXT PRIMARY KEY, show_id TEXT NOT NULL REFERENCES shows(id) ON DELETE CASCADE,
        position INTEGER NOT NULL, title TEXT NOT NULL, url TEXT NOT NULL, mime TEXT NOT NULL,
        duration_sec INTEGER NOT NULL, published_at INTEGER, cover TEXT, notes TEXT NOT NULL,
        extras_json TEXT NOT NULL);
    CREATE INDEX episodes_show ON episodes (show_id, position);
    CREATE TABLE episode_texts (
        id TEXT PRIMARY KEY REFERENCES episodes(id) ON DELETE CASCADE,
        chapters_json TEXT NOT NULL, transcript_json TEXT NOT NULL);
    CREATE TABLE heard_until (
        id TEXT PRIMARY KEY, position_sec REAL NOT NULL, played INTEGER NOT NULL,
        updated_at INTEGER NOT NULL);";

/// Schema step: the video a transcript was taken from, when the feed has none of its own.
pub const CAPTIONS: &str = "ALTER TABLE episode_texts ADD COLUMN captions_of TEXT;";

/// What goes with the audio of one part, as fetched before.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Texts {
    pub chapters: Vec<Chapter>,
    pub said: Vec<Said>,
    /// The YouTube video whose captions `said` are.
    pub captions_of: Option<String>,
}

/// From this place on are the parts their source no longer has.
const GONE: i64 = 1_000_000;
const UNSAVED_MS: i64 = 30 * 24 * 60 * 60 * 1000;
/// New episodes of all subscriptions shown together.
const LATEST: u32 = 50;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Podcast,
    Book,
}

impl Kind {
    fn prefix(self) -> &'static str {
        match self {
            Self::Podcast => "pod",
            Self::Book => "book",
        }
    }

    /// Whether the id is that of a part of this kind.
    pub fn owns(self, id: &str) -> bool {
        id.split_once(':').is_some_and(|(p, _)| p == self.prefix())
    }

    fn name(self) -> &'static str {
        match self {
            Self::Podcast => "podcast",
            Self::Book => "book",
        }
    }

    fn from_name(name: &str) -> Self {
        if name == "book" {
            Self::Book
        } else {
            Self::Podcast
        }
    }
}

/// One found in a directory, before it is opened.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Found {
    pub kind: Kind,
    /// What to open it with: the address of a feed, or of a book's page.
    pub source: String,
    pub title: String,
    pub author: String,
    pub cover_url: Option<String>,
}

/// A chapter mark inside one part.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Chapter {
    pub start_sec: f64,
    pub title: String,
}

/// What a feed says of an episode beside its audio.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Extras {
    pub chapters: Vec<Chapter>,
    pub chapters_url: Option<String>,
    /// Address and type, the best one first.
    pub transcripts: Vec<(String, String)>,
    /// Hosts and guests, or who reads.
    pub people: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Episode {
    /// The same each time the source is read.
    pub key: String,
    pub title: String,
    pub url: String,
    pub mime: String,
    pub duration_sec: u32,
    pub published_at: Option<i64>,
    pub cover: Option<String>,
    /// HTML, as it came.
    pub notes: String,
    pub extras: Extras,
}

/// A Show as its source has it now.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Fetched {
    pub title: String,
    pub author: String,
    pub cover: Option<String>,
    pub about: String,
    pub episodes: Vec<Episode>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Show {
    pub id: String,
    pub kind: Kind,
    pub source: String,
    pub title: String,
    pub author: String,
    pub cover_url: Option<String>,
    pub saved: bool,
}

/// An episode or chapter in a list.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Part {
    pub track: Track,
    pub published_at: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Page {
    pub show: Show,
    pub about: Vec<notes::Line>,
    pub parts: Vec<Part>,
}

/// Where listening stopped.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Heard {
    pub position_sec: f64,
    pub played: bool,
}

/// All that is kept about one part, for playing it and for its details.
pub struct Stored {
    pub url: String,
    pub mime: String,
    pub notes: String,
    pub extras: Extras,
}

fn hash(text: &str) -> String {
    let digest = Sha1::digest(text.as_bytes());
    digest[..10].iter().map(|b| format!("{b:02x}")).collect()
}

pub fn show_id(kind: Kind, source: &str) -> String {
    format!("{}:show-{}", kind.prefix(), hash(source))
}

fn show_from(row: &Row) -> rusqlite::Result<Show> {
    Ok(Show {
        id: row.get("id")?,
        kind: Kind::from_name(&row.get::<_, String>("kind")?),
        source: row.get("source")?,
        title: row.get("title")?,
        author: row.get("author")?,
        cover_url: row.get("cover")?,
        saved: row.get::<_, Option<i64>>("saved_at")?.is_some(),
    })
}

/// A row of `PARTS`.
const PARTS: &str = "SELECT e.id, e.title, e.duration_sec, e.published_at,
    COALESCE(e.cover, s.cover) AS cover, s.id AS show_id, s.title AS show_title
    FROM episodes e JOIN shows s ON s.id = e.show_id";

fn part_from(row: &Row) -> rusqlite::Result<Part> {
    let show: String = row.get("show_title")?;
    Ok(Part {
        track: Track {
            video_id: row.get("id")?,
            title: row.get("title")?,
            artists: vec![show.clone()],
            artist_id: None,
            album: Some(AlbumRef {
                browse_id: Some(row.get("show_id")?),
                title: show,
            }),
            duration_sec: row.get("duration_sec")?,
            thumbnail_url: row.get("cover")?,
            explicit: false,
        },
        published_at: row.get("published_at")?,
    })
}

impl LibraryRepo {
    /// Writes down what the source has now. A part that is gone from it goes here too,
    /// unless it was begun or downloaded.
    pub fn keep_show(&self, kind: Kind, source: &str, fetched: &Fetched) -> Result<String> {
        let id = show_id(kind, source);
        let mut db = self.db();
        let tx = db.transaction()?;
        tx.execute(
            "INSERT INTO shows VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, NULL, ?8)
             ON CONFLICT(id) DO UPDATE SET title = excluded.title, author = excluded.author,
                cover = excluded.cover, about = excluded.about, fetched_at = excluded.fetched_at",
            params![
                id,
                kind.name(),
                source,
                fetched.title,
                fetched.author,
                fetched.cover,
                fetched.about,
                now()
            ],
        )?;
        // What the source has no more keeps such a place, after what it has.
        tx.execute(
            "UPDATE episodes SET position = position + ?2 WHERE show_id = ?1 AND position < ?2",
            params![id, GONE],
        )?;
        for (position, e) in fetched.episodes.iter().enumerate() {
            let extras = serde_json::to_string(&e.extras)
                .map_err(|e| AppError::new(Code::Internal, e.to_string()))?;
            tx.execute(
                "INSERT INTO episodes VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
                 ON CONFLICT(id) DO UPDATE SET position = excluded.position, title = excluded.title,
                    url = excluded.url, mime = excluded.mime, duration_sec = excluded.duration_sec,
                    published_at = excluded.published_at, cover = excluded.cover,
                    notes = excluded.notes, extras_json = excluded.extras_json",
                params![
                    format!(
                        "{}:{}",
                        kind.prefix(),
                        hash(&format!("{source}\n{}", e.key))
                    ),
                    id,
                    position as i64,
                    e.title,
                    e.url,
                    e.mime,
                    e.duration_sec,
                    e.published_at,
                    e.cover,
                    e.notes,
                    extras
                ],
            )?;
        }
        tx.execute(
            "DELETE FROM episodes WHERE show_id = ?1 AND position >= ?2
             AND id NOT IN (SELECT id FROM heard_until) AND id NOT IN (SELECT video_id FROM downloads)",
            params![id, GONE],
        )?;
        tx.commit()?;
        Ok(id)
    }

    fn show_row(&self, id: &str) -> Result<(Show, String)> {
        self.db()
            .query_row("SELECT * FROM shows WHERE id = ?1", [id], |r| {
                Ok((show_from(r)?, r.get("about")?))
            })
            .optional()?
            .ok_or_else(|| AppError::new(Code::NotFound, "Nothing is known of this one"))
    }

    pub fn show(&self, id: &str) -> Result<Page> {
        let (show, about) = self.show_row(id)?;
        let db = self.db();
        let mut statement = db.prepare(&format!("{PARTS} WHERE s.id = ?1 ORDER BY e.position"))?;
        let parts = statement
            .query_map([id], part_from)?
            .collect::<rusqlite::Result<_>>()?;
        Ok(Page {
            show,
            about: notes::lines(&about),
            parts,
        })
    }

    pub fn save_show(&self, id: &str, saved: bool) -> Result<()> {
        self.db().execute(
            "UPDATE shows SET saved_at = ?2 WHERE id = ?1",
            params![id, saved.then(now)],
        )?;
        Ok(())
    }

    pub fn saved_shows(&self, kind: Kind) -> Result<Vec<Show>> {
        let db = self.db();
        let mut statement = db.prepare(
            "SELECT * FROM shows WHERE kind = ?1 AND saved_at IS NOT NULL ORDER BY title COLLATE NOCASE",
        )?;
        let rows = statement
            .query_map([kind.name()], show_from)?
            .collect::<rusqlite::Result<_>>()?;
        Ok(rows)
    }

    /// The newest episodes of every subscription that were not played.
    pub fn latest_episodes(&self) -> Result<Vec<Part>> {
        let db = self.db();
        let mut statement = db.prepare(&format!(
            "{PARTS} LEFT JOIN heard_until h ON h.id = e.id
             WHERE s.kind = 'podcast' AND s.saved_at IS NOT NULL AND COALESCE(h.played, 0) = 0
             ORDER BY e.published_at DESC LIMIT ?1"
        ))?;
        let rows = statement
            .query_map([LATEST], part_from)?
            .collect::<rusqlite::Result<_>>()?;
        Ok(rows)
    }

    /// Those begun and not finished, the last one heard first.
    pub fn unfinished(&self, kind: Kind) -> Result<Vec<Part>> {
        let db = self.db();
        let mut statement = db.prepare(&format!(
            "{PARTS} JOIN heard_until h ON h.id = e.id
             WHERE s.kind = ?1 AND h.played = 0 AND h.position_sec > 0
             ORDER BY h.updated_at DESC LIMIT ?2"
        ))?;
        let rows = statement
            .query_map(params![kind.name(), LATEST], part_from)?
            .collect::<rusqlite::Result<_>>()?;
        Ok(rows)
    }

    pub fn part(&self, id: &str) -> Result<Part> {
        self.db()
            .query_row(&format!("{PARTS} WHERE e.id = ?1"), [id], part_from)
            .optional()?
            .ok_or_else(|| AppError::new(Code::NotFound, "Kumo does not have this any more"))
    }

    pub fn stored_part(&self, id: &str) -> Result<Stored> {
        self.db()
            .query_row(
                "SELECT url, mime, notes, extras_json FROM episodes WHERE id = ?1",
                [id],
                |r| {
                    Ok(Stored {
                        url: r.get(0)?,
                        mime: r.get(1)?,
                        notes: r.get(2)?,
                        extras: serde_json::from_str(&r.get::<_, String>(3)?).unwrap_or_default(),
                    })
                },
            )
            .optional()?
            .ok_or_else(|| AppError::new(Code::NotFound, "Kumo does not have this any more"))
    }

    /// Chapters and transcript fetched before.
    pub fn episode_texts(&self, id: &str) -> Result<Option<Texts>> {
        let texts: Option<(String, String, Option<String>)> = self
            .db()
            .query_row(
                "SELECT chapters_json, transcript_json, captions_of FROM episode_texts
                 WHERE id = ?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;
        Ok(texts.and_then(|(chapters, said, captions_of)| {
            Some(Texts {
                chapters: serde_json::from_str(&chapters).ok()?,
                said: serde_json::from_str(&said).ok()?,
                captions_of,
            })
        }))
    }

    pub fn keep_episode_texts(&self, id: &str, texts: &Texts) -> Result<()> {
        let json = |e: serde_json::Error| AppError::new(Code::Internal, e.to_string());
        self.db().execute(
            "INSERT OR REPLACE INTO episode_texts (id, chapters_json, transcript_json, captions_of)
             VALUES (?1, ?2, ?3, ?4)",
            params![
                id,
                serde_json::to_string(&texts.chapters).map_err(json)?,
                serde_json::to_string(&texts.said).map_err(json)?,
                texts.captions_of
            ],
        )?;
        Ok(())
    }

    pub fn heard_until(&self) -> Result<HashMap<String, Heard>> {
        let db = self.db();
        let mut statement = db.prepare("SELECT id, position_sec, played FROM heard_until")?;
        let rows = statement
            .query_map([], |r| {
                Ok((
                    r.get(0)?,
                    Heard {
                        position_sec: r.get(1)?,
                        played: r.get(2)?,
                    },
                ))
            })?
            .collect::<rusqlite::Result<_>>()?;
        Ok(rows)
    }

    pub fn set_heard(&self, id: &str, heard: Heard) -> Result<()> {
        let position = heard.position_sec.max(0.0);
        if position == 0.0 && !heard.played {
            self.db()
                .execute("DELETE FROM heard_until WHERE id = ?1", [id])?;
            return Ok(());
        }
        self.db().execute(
            "INSERT OR REPLACE INTO heard_until VALUES (?1, ?2, ?3, ?4)",
            params![id, position, heard.played, now()],
        )?;
        Ok(())
    }

    /// The cover of something kept here: only these are fetched from any host there is.
    pub fn knows_cover(&self, url: &str) -> Result<bool> {
        Ok(self.db().query_row(
            "SELECT EXISTS (SELECT 1 FROM shows WHERE cover = ?1)
                 OR EXISTS (SELECT 1 FROM episodes WHERE cover = ?1)
                 OR EXISTS (SELECT 1 FROM stations WHERE cover = ?1)",
            [url],
            |r| r.get(0),
        )?)
    }

    /// Forgets the Shows that were only looked at, long ago.
    pub fn drop_unsaved_shows(&self) -> Result<()> {
        self.db().execute(
            "DELETE FROM shows WHERE saved_at IS NULL AND fetched_at < ?1
             AND id NOT IN (SELECT show_id FROM episodes WHERE id IN (SELECT video_id FROM downloads)
                 OR id IN (SELECT id FROM heard_until WHERE updated_at >= ?1))",
            [now() - UNSAVED_MS],
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::tests::repo;

    fn episode(key: &str, published_at: i64) -> Episode {
        Episode {
            key: key.into(),
            title: format!("Episode {key}"),
            url: format!("https://example.com/{key}.mp3"),
            mime: "audio/mpeg".into(),
            duration_sec: 100,
            published_at: Some(published_at),
            ..Episode::default()
        }
    }

    fn show(episodes: Vec<Episode>) -> Fetched {
        Fetched {
            title: "Talk".into(),
            author: "Ana".into(),
            cover: Some("https://example.com/c.jpg".into()),
            about: "<b>About</b> it".into(),
            episodes,
        }
    }

    const FEED: &str = "https://example.com/rss";

    #[test]
    fn a_show_is_kept_and_brought_up_to_date() {
        let (_dir, repo) = repo();
        let first = show(vec![episode("2", 2), episode("1", 1)]);
        let id = repo.keep_show(Kind::Podcast, FEED, &first).unwrap();
        let page = repo.show(&id).unwrap();
        assert!(!page.show.saved);
        assert_eq!(page.parts[0].track.title, "Episode 2");
        let track = &page.parts[0].track;
        assert!(track.video_id.starts_with("pod:"));
        assert_eq!(
            track.album.as_ref().unwrap().browse_id.as_deref(),
            Some(&*id)
        );
        assert_eq!(
            repo.part(&track.video_id).unwrap().track.video_id,
            track.video_id
        );
        assert_eq!(
            repo.stored_part(&track.video_id).unwrap().mime,
            "audio/mpeg"
        );
        assert!(repo.knows_cover("https://example.com/c.jpg").unwrap());
        assert!(!repo.knows_cover("https://example.com/d.jpg").unwrap());

        // Subscribed, and "2" half heard: it stays when the feed drops it.
        repo.save_show(&id, true).unwrap();
        let half = Heard {
            position_sec: 50.0,
            played: false,
        };
        repo.set_heard(&track.video_id, half).unwrap();
        repo.keep_show(Kind::Podcast, FEED, &show(vec![episode("3", 3)]))
            .unwrap();
        let page = repo.show(&id).unwrap();
        assert!(page.show.saved);
        let titles: Vec<_> = page.parts.iter().map(|p| p.track.title.as_str()).collect();
        assert_eq!(titles, ["Episode 3", "Episode 2"]);
    }

    #[test]
    fn texts_are_kept_with_where_they_are_from() {
        let (_dir, repo) = repo();
        let shown = show(vec![episode("1", 1)]);
        let id = repo.keep_show(Kind::Podcast, FEED, &shown).unwrap();
        let id = &repo.show(&id).unwrap().parts[0].track.video_id;
        assert_eq!(repo.episode_texts(id).unwrap(), None);
        let mut texts = Texts::default();
        repo.keep_episode_texts(id, &texts).unwrap();
        texts.said.push(Said {
            start_sec: 1.5,
            speaker: None,
            text: "Good evening".into(),
        });
        texts.captions_of = Some("video".into());
        repo.keep_episode_texts(id, &texts).unwrap();
        assert_eq!(repo.episode_texts(id).unwrap(), Some(texts));
    }

    #[test]
    fn new_and_unfinished_episodes_are_listed() {
        let (_dir, repo) = repo();
        let id = repo
            .keep_show(
                Kind::Podcast,
                FEED,
                &show(vec![episode("2", 2), episode("1", 1)]),
            )
            .unwrap();
        assert!(repo.latest_episodes().unwrap().is_empty());
        repo.save_show(&id, true).unwrap();
        let latest = repo.latest_episodes().unwrap();
        assert_eq!(latest.len(), 2);
        let first = latest[0].track.video_id.clone();
        let heard = |position_sec, played| Heard {
            position_sec,
            played,
        };
        repo.set_heard(&first, heard(12.0, false)).unwrap();
        assert_eq!(
            repo.unfinished(Kind::Podcast).unwrap()[0].track.video_id,
            first
        );
        repo.set_heard(&first, heard(0.0, true)).unwrap();
        assert!(repo.unfinished(Kind::Podcast).unwrap().is_empty());
        assert_eq!(repo.latest_episodes().unwrap().len(), 1);
        // Marked as not played: as if never begun.
        repo.set_heard(&first, heard(0.0, false)).unwrap();
        assert!(repo.heard_until().unwrap().is_empty());
    }

    #[test]
    fn a_backup_carries_subscriptions_and_progress() {
        let (dir, repo) = repo();
        let id = repo
            .keep_show(Kind::Podcast, FEED, &show(vec![episode("1", 1)]))
            .unwrap();
        repo.save_show(&id, true).unwrap();
        let part = repo.show(&id).unwrap().parts[0].track.video_id.clone();
        let heard = Heard {
            position_sec: 9.0,
            played: false,
        };
        repo.set_heard(&part, heard).unwrap();
        let copy = dir.path().join("copy.db");
        repo.copy_to(&copy).unwrap();
        repo.save_show(&id, false).unwrap();
        repo.db().execute("DELETE FROM heard_until", []).unwrap();
        repo.replace_from(&copy).unwrap();
        assert_eq!(repo.saved_shows(Kind::Podcast).unwrap().len(), 1);
        assert_eq!(repo.heard_until().unwrap()[&part], heard);
    }
}
