//! Rule-based playlists: saved conditions, matched against the Library and the
//! history every time the list is opened, so it is never stale.

use std::collections::{BTreeMap, HashSet};

use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::error::{AppError, Code, Result};
use crate::library::{now, track_from, LibraryRepo};
use crate::model::Track;

pub const SCHEMA: &str = "
    CREATE TABLE rule_playlists (
        id TEXT PRIMARY KEY, name TEXT NOT NULL, rules_json TEXT NOT NULL,
        created_at INTEGER NOT NULL);";

const DAY_MS: i64 = 24 * 60 * 60 * 1000;

/// One condition; a playlist's Tracks meet all of its rules.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Rule {
    Liked {
        value: bool,
    },
    /// How often it was played, ever or in the last `days`.
    Plays {
        op: Compare,
        count: u32,
        days: Option<u32>,
    },
    /// An Artist's name contains this, or none does.
    Artist {
        name: String,
        exclude: bool,
    },
    /// Its tempo is in this range. A Track not analysed yet does not match.
    Bpm {
        min: u32,
        max: u32,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Compare {
    AtLeast,
    AtMost,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RulePlaylist {
    pub id: String,
    pub name: String,
    pub rules: Vec<Rule>,
}

/// A Track the user has kept or heard, with what the rules ask about.
#[derive(Debug, Clone)]
pub struct Candidate {
    pub track: Track,
    /// When it was liked.
    pub liked_at: Option<i64>,
    /// The start of every listen that counted, oldest first.
    pub plays: Vec<i64>,
    /// Once analysed, and only where there is a beat.
    pub bpm: Option<f64>,
}

/// Every Track in a Library playlist or in the history, by videoId.
pub fn candidates(library: &LibraryRepo) -> Result<Vec<Candidate>> {
    let mut all = BTreeMap::new();
    let listens = library.listens(None, None)?;
    {
        let db = library.db();
        let mut statement = db.prepare(
            "SELECT t.*, p.added_at AS liked_at FROM tracks t
             LEFT JOIN playlist_tracks p ON p.video_id = t.video_id AND p.playlist_id = 'liked'",
        )?;
        let rows = statement.query_map([], |r| {
            Ok(Candidate {
                track: track_from(r)?,
                liked_at: r.get("liked_at")?,
                plays: Vec::new(),
                bpm: None,
            })
        })?;
        for row in rows {
            let row = row?;
            if !crate::origin::is_music(&row.track.video_id) {
                continue;
            }
            all.insert(row.track.video_id.clone(), row);
        }
    }
    for listen in listens {
        let candidate = all
            .entry(listen.track.video_id.clone())
            .or_insert_with(|| Candidate {
                track: listen.track.clone(),
                liked_at: None,
                plays: Vec::new(),
                bpm: None,
            });
        if listen.counted {
            candidate.plays.push(listen.started_at);
        }
    }
    let ids: Vec<String> = all.keys().cloned().collect();
    for tone in library.tones(&ids)? {
        if let Some(candidate) = all.get_mut(&tone.video_id) {
            candidate.bpm = tone.bpm;
        }
    }
    Ok(all.into_values().collect())
}

fn matches(rule: &Rule, c: &Candidate, now: i64) -> bool {
    match rule {
        Rule::Liked { value } => c.liked_at.is_some() == *value,
        Rule::Plays { op, count, days } => {
            let since = days.map_or(i64::MIN, |d| now - i64::from(d) * DAY_MS);
            let played = c.plays.iter().filter(|at| **at >= since).count() as u64;
            match op {
                Compare::AtLeast => played >= u64::from(*count),
                Compare::AtMost => played <= u64::from(*count),
            }
        }
        Rule::Artist { name, exclude } => {
            let wanted = name.trim().to_lowercase();
            let found = c
                .track
                .artists
                .iter()
                .any(|a| a.to_lowercase().contains(&wanted));
            found != *exclude
        }
        Rule::Bpm { min, max } => c.bpm.is_some_and(|bpm| {
            // As shown, which is rounded.
            (f64::from(*min)..=f64::from(*max)).contains(&bpm.round())
        }),
    }
}

/// The Tracks meeting every rule, the most played first.
pub fn evaluate(rules: &[Rule], candidates: Vec<Candidate>, now: i64) -> Vec<Track> {
    let mut found: Vec<_> = candidates
        .into_iter()
        .filter(|c| rules.iter().all(|r| matches(r, c, now)))
        .collect();
    found.sort_by(|a, b| {
        b.plays
            .len()
            .cmp(&a.plays.len())
            .then_with(|| a.track.title.cmp(&b.track.title))
    });
    let mut seen = HashSet::new();
    found
        .into_iter()
        .map(|c| c.track)
        .filter(|t| seen.insert(t.video_id.clone()))
        .collect()
}

#[derive(Debug, Serialize)]
pub struct RulePage {
    pub playlist: RulePlaylist,
    pub tracks: Vec<Track>,
}

fn read(id: String, name: String, json: String) -> Result<RulePlaylist> {
    let rules = serde_json::from_str(&json)
        .map_err(|e| AppError::new(Code::Parse, format!("Unknown rule: {e}")))?;
    Ok(RulePlaylist { id, name, rules })
}

fn valid(name: &str, rules: &[Rule]) -> Result<()> {
    let blank_artist = rules
        .iter()
        .any(|r| matches!(r, Rule::Artist { name, .. } if name.trim().is_empty()));
    if name.trim().is_empty() || rules.is_empty() || blank_artist {
        return Err(AppError::new(Code::InvalidInput, "Incomplete rules"));
    }
    Ok(())
}

impl LibraryRepo {
    pub fn rule_playlists(&self) -> Result<Vec<RulePlaylist>> {
        let db = self.db();
        let mut statement =
            db.prepare("SELECT id, name, rules_json FROM rule_playlists ORDER BY created_at, id")?;
        let rows = statement
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .collect::<rusqlite::Result<Vec<(String, String, String)>>>()?;
        // One this version cannot read is left out, not allowed to hide the others.
        Ok(rows
            .into_iter()
            .filter_map(|(id, name, json)| read(id, name, json).ok())
            .collect())
    }

    /// Creates one, or with an `id` changes it. Returns its id.
    pub fn save_rule_playlist(
        &self,
        id: Option<&str>,
        name: &str,
        rules: &[Rule],
    ) -> Result<String> {
        valid(name, rules)?;
        let json = serde_json::to_string(rules)
            .map_err(|e| AppError::new(Code::Internal, e.to_string()))?;
        let db = self.db();
        match id {
            Some(id) => {
                let changed = db.execute(
                    "UPDATE rule_playlists SET name = ?2, rules_json = ?3 WHERE id = ?1",
                    params![id, name.trim(), json],
                )?;
                if changed == 0 {
                    return Err(AppError::new(Code::NotFound, "Rule playlist not found"));
                }
                Ok(id.to_string())
            }
            None => {
                let id: String =
                    db.query_row("SELECT lower(hex(randomblob(16)))", [], |r| r.get(0))?;
                db.execute(
                    "INSERT INTO rule_playlists VALUES (?1, ?2, ?3, ?4)",
                    params![id, name.trim(), json, now()],
                )?;
                Ok(id)
            }
        }
    }

    pub fn delete_rule_playlist(&self, id: &str) -> Result<()> {
        self.db()
            .execute("DELETE FROM rule_playlists WHERE id = ?1", [id])?;
        Ok(())
    }

    /// What would match these rules now, while they are being changed.
    pub fn rules_preview(&self, rules: &[Rule]) -> Result<Vec<Track>> {
        // A name still being typed asks for nothing yet.
        let asked: Vec<Rule> = rules
            .iter()
            .filter(|r| !matches!(r, Rule::Artist { name, .. } if name.trim().is_empty()))
            .cloned()
            .collect();
        if asked.is_empty() {
            return Ok(Vec::new());
        }
        Ok(evaluate(&asked, candidates(self)?, now()))
    }

    /// The playlist and what matches it now.
    pub fn rule_page(&self, id: &str) -> Result<RulePage> {
        let row: Option<(String, String)> = self
            .db()
            .query_row(
                "SELECT name, rules_json FROM rule_playlists WHERE id = ?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let (name, json) =
            row.ok_or_else(|| AppError::new(Code::NotFound, "Rule playlist not found"))?;
        let playlist = read(id.to_string(), name, json)?;
        let tracks = evaluate(&playlist.rules, candidates(self)?, now());
        Ok(RulePage { playlist, tracks })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::tests::{repo, track};
    use crate::history::{History, Play};

    fn play(library: &LibraryRepo, id: &str, artist: &str, started_at: i64) {
        History::default()
            .record(
                library,
                &Play {
                    track: track(id, artist),
                    started_at,
                    listened_sec: 150,
                    finished: true,
                },
            )
            .unwrap();
    }

    fn ids(library: &LibraryRepo, rules: &[Rule]) -> Vec<String> {
        let id = library.save_rule_playlist(None, "R", rules).unwrap();
        library
            .rule_page(&id)
            .unwrap()
            .tracks
            .into_iter()
            .map(|t| t.video_id)
            .collect()
    }

    #[test]
    fn rules_match_the_library_and_history_and_follow_their_changes() {
        let (_dir, repo) = repo();
        repo.toggle_liked(&track("liked", "Kumo Band")).unwrap();
        repo.toggle_liked(&track("often", "Other")).unwrap();
        let day = 24 * 60 * 60 * 1000;
        let start = now() - 1000;
        for i in 0..3 {
            play(&repo, "often", "Other", start + i);
        }
        play(&repo, "heard", "Kumo Band", now() - 100 * day);

        let liked = Rule::Liked { value: true };
        let rarely = Rule::Plays {
            op: Compare::AtMost,
            count: 2,
            days: None,
        };
        assert_eq!(ids(&repo, &[liked.clone(), rarely.clone()]), ["liked"]);
        let artist = |exclude| Rule::Artist {
            name: "kumo".into(),
            exclude,
        };
        assert_eq!(ids(&repo, &[artist(false)]), ["heard", "liked"]);
        assert_eq!(ids(&repo, &[artist(true)]), ["often"]);
        let recently = Rule::Plays {
            op: Compare::AtLeast,
            count: 1,
            days: Some(30),
        };
        assert_eq!(ids(&repo, &[recently]), ["often"]);

        // While they are being changed: a name still being typed does not count yet.
        let blank = Rule::Artist {
            name: " ".into(),
            exclude: false,
        };
        let seen = repo.rules_preview(&[liked.clone(), blank.clone()]).unwrap();
        assert_eq!(seen.len(), 2);
        assert!(repo.rules_preview(&[blank]).unwrap().is_empty());

        let saved = repo.save_rule_playlist(None, "Live", &[liked]).unwrap();
        assert_eq!(repo.rule_page(&saved).unwrap().tracks.len(), 2);
        repo.toggle_liked(&track("liked", "Kumo Band")).unwrap();
        assert_eq!(repo.rule_page(&saved).unwrap().tracks.len(), 1);
    }

    #[test]
    fn a_tempo_rule_matches_only_what_was_analysed() {
        let (_dir, repo) = repo();
        for id in ["slow", "fast", "unknown"] {
            repo.toggle_liked(&track(id, "A")).unwrap();
        }
        for (id, bpm) in [("slow", 89.6), ("fast", 140.0)] {
            let analysis = crate::engine::analysis::Analysis {
                bpm: Some(bpm),
                ..Default::default()
            };
            repo.save_analysis(id, &analysis).unwrap();
        }
        let range = Rule::Bpm { min: 90, max: 100 };
        assert_eq!(ids(&repo, &[range]), ["slow"]);
    }

    #[test]
    fn rules_survive_a_reopen_and_can_be_changed_and_deleted() {
        let (dir, repo) = repo();
        let rules = vec![Rule::Liked { value: false }];
        let id = repo.save_rule_playlist(None, " New ", &rules).unwrap();
        repo.save_rule_playlist(Some(&id), "Renamed", &rules)
            .unwrap();
        drop(repo);
        let repo = LibraryRepo::open(&dir.path().join("kumo.db")).unwrap();
        assert_eq!(
            repo.rule_playlists().unwrap(),
            [RulePlaylist {
                id: id.clone(),
                name: "Renamed".into(),
                rules
            }]
        );
        repo.delete_rule_playlist(&id).unwrap();
        assert_eq!(repo.rule_page(&id).unwrap_err().code, Code::NotFound);
    }

    #[test]
    fn refuses_rules_that_would_match_by_accident() {
        let (_dir, repo) = repo();
        let blank = Rule::Artist {
            name: " ".into(),
            exclude: false,
        };
        for rules in [vec![], vec![blank]] {
            assert_eq!(
                repo.save_rule_playlist(None, "R", &rules).unwrap_err().code,
                Code::InvalidInput
            );
        }
    }
}
