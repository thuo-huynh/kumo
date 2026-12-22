//! Smart lists: the ones Kumo makes by itself from what is kept and heard. All are
//! worked out on this computer; only Discovery looks Tracks up in the Catalog.

use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};

use chrono::{DateTime, Datelike, TimeZone, Timelike};
use serde::Serialize;

use crate::error::Result;
use crate::library::{Block, LibraryRepo, Playlist};
use crate::model::Track;
use crate::rules::{candidates, Candidate};

/// A shorter list says too little to be shown.
const MIN_TRACKS: usize = 5;
const MAX_TRACKS: usize = 50;
const MIX_TRACKS: usize = 30;
const ARTISTS: usize = 3;
const DAY_MS: i64 = 24 * 60 * 60 * 1000;
/// A liked Track not played for this long has been forgotten.
const FORGOTTEN_DAYS: i64 = 60;

#[derive(Debug, Serialize)]
pub struct SmartList {
    /// `daylist`, `dailyMix`, `monthFavourites`, `forgotten`, `bestAll`, `best-<year>`.
    pub id: String,
    /// The time of day a daylist is for.
    pub part: Option<&'static str>,
    pub tracks: Vec<Track>,
}

#[derive(Debug, Serialize)]
pub struct SmartLists {
    pub lists: Vec<SmartList>,
    /// There is enough history to say whose other songs to look for.
    pub discovery: bool,
}

/// The one place automatic lists drop what the user does not want: blocked or
/// snoozed Tracks and Artists, and explicit ones if so set.
pub struct Filter {
    pub blocks: Vec<Block>,
    pub skip_explicit: bool,
}

impl Filter {
    pub fn allows(&self, t: &Track) -> bool {
        if t.explicit && self.skip_explicit {
            return false;
        }
        // `blocks()` has already dropped the Snoozes that ended.
        !self.blocks.iter().any(|b| {
            if b.kind == "track" {
                b.id == t.video_id
            } else {
                t.artist_id.as_ref() == Some(&b.id) || t.artists.contains(&b.id)
            }
        })
    }
}

pub(crate) fn part_of_day(hour: u32) -> &'static str {
    match hour {
        5..=11 => "morning",
        12..=16 => "afternoon",
        17..=21 => "evening",
        _ => "night",
    }
}

/// The Tracks with at least one play that `wanted` accepts, most such plays first.
fn ranked(all: &[Candidate], wanted: impl Fn(i64) -> bool) -> Vec<Track> {
    let mut found: Vec<_> = all
        .iter()
        .map(|c| (c.plays.iter().filter(|at| wanted(**at)).count(), c))
        .filter(|(n, _)| *n > 0)
        .collect();
    found.sort_by(|a, b| {
        b.0.cmp(&a.0)
            .then_with(|| b.1.plays.last().cmp(&a.1.plays.last()))
            .then_with(|| a.1.track.video_id.cmp(&b.1.track.video_id))
    });
    found
        .into_iter()
        .take(MAX_TRACKS)
        .map(|(_, c)| c.track.clone())
        .collect()
}

/// The most played Artists: name, channel id and plays.
fn top_artists(all: &[Candidate]) -> Vec<(String, Option<String>, usize)> {
    let mut artists: HashMap<&str, (Option<&String>, usize)> = HashMap::new();
    for c in all.iter().filter(|c| !c.plays.is_empty()) {
        if let Some(name) = c.track.artists.first() {
            let entry = artists.entry(name).or_default();
            entry.0 = entry.0.or(c.track.artist_id.as_ref());
            entry.1 += c.plays.len();
        }
    }
    let mut artists: Vec<_> = artists
        .into_iter()
        .map(|(name, (id, plays))| (name.to_string(), id.cloned(), plays))
        .collect();
    artists.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| a.0.cmp(&b.0)));
    artists.truncate(ARTISTS);
    artists
}

/// Tracks of the top Artists, in an order that holds for the day.
fn daily_mix(all: &[Candidate], day: i32) -> Vec<Track> {
    let artists: HashSet<String> = top_artists(all).into_iter().map(|a| a.0).collect();
    let mut tracks: Vec<Track> = all
        .iter()
        .map(|c| &c.track)
        .filter(|t| t.artists.first().is_some_and(|a| artists.contains(a)))
        .cloned()
        .collect();
    tracks.sort_by_cached_key(|t| {
        let mut hasher = DefaultHasher::new();
        (day, &t.video_id).hash(&mut hasher);
        hasher.finish()
    });
    tracks.truncate(MIX_TRACKS);
    tracks
}

/// Liked long ago and not played lately. Empty until the history goes back far
/// enough to tell.
fn forgotten(all: &[Candidate], first_listen: Option<i64>, now: i64) -> Vec<Track> {
    let since = now - FORGOTTEN_DAYS * DAY_MS;
    if !matches!(first_listen, Some(at) if at <= since) {
        return Vec::new();
    }
    let mut found: Vec<_> = all
        .iter()
        .filter(|c| c.liked_at.is_some_and(|at| at <= since))
        .filter(|c| !matches!(c.plays.last(), Some(at) if *at >= since))
        .collect();
    found.sort_by_key(|c| (c.plays.last(), c.liked_at));
    found
        .into_iter()
        .take(MAX_TRACKS)
        .map(|c| c.track.clone())
        .collect()
}

fn allowed_candidates(library: &LibraryRepo, filter: &Filter) -> Result<Vec<Candidate>> {
    let mut all = candidates(library)?;
    all.retain(|c| filter.allows(&c.track));
    Ok(all)
}

pub fn smart_lists<Tz: TimeZone>(
    library: &LibraryRepo,
    filter: &Filter,
    now: DateTime<Tz>,
) -> Result<SmartLists> {
    let all = allowed_candidates(library, filter)?;
    let zone = now.timezone();
    let local = |ms: i64| zone.timestamp_millis_opt(ms).single();
    let part = part_of_day(now.hour());
    let month = (now.year(), now.month());

    let mut lists = vec![
        (
            "daylist".to_string(),
            Some(part),
            ranked(&all, |at| {
                local(at).is_some_and(|d| part_of_day(d.hour()) == part)
            }),
        ),
        (
            "dailyMix".to_string(),
            None,
            daily_mix(&all, now.num_days_from_ce()),
        ),
        (
            "monthFavourites".to_string(),
            None,
            ranked(&all, |at| {
                local(at).is_some_and(|d| (d.year(), d.month()) == month)
            }),
        ),
        (
            "forgotten".to_string(),
            None,
            forgotten(
                &all,
                library.listens(None, None)?.first().map(|l| l.started_at),
                now.timestamp_millis(),
            ),
        ),
        ("bestAll".to_string(), None, ranked(&all, |_| true)),
    ];
    let mut years: Vec<i32> = all
        .iter()
        .flat_map(|c| &c.plays)
        .filter_map(|at| local(*at).map(|d| d.year()))
        .collect();
    years.sort_unstable_by(|a, b| b.cmp(a));
    years.dedup();
    for year in years {
        let tracks = ranked(&all, |at| local(at).is_some_and(|d| d.year() == year));
        lists.push((format!("best-{year}"), None, tracks));
    }

    Ok(SmartLists {
        lists: lists
            .into_iter()
            .filter(|(_, _, tracks)| tracks.len() >= MIN_TRACKS)
            .map(|(id, part, tracks)| SmartList { id, part, tracks })
            .collect(),
        discovery: !discovery_artists(&all).is_empty(),
    })
}

/// The channels to take new songs from: the top Artists, once there are a few plays.
fn discovery_artists(all: &[Candidate]) -> Vec<String> {
    if all.iter().map(|c| c.plays.len()).sum::<usize>() < MIN_TRACKS {
        return Vec::new();
    }
    top_artists(all).into_iter().filter_map(|a| a.1).collect()
}

/// What Discovery needs before it asks the Catalog.
pub struct Discovery {
    pub artists: Vec<String>,
    known: HashSet<String>,
}

pub fn discovery(library: &LibraryRepo, filter: &Filter) -> Result<Discovery> {
    let all = allowed_candidates(library, filter)?;
    Ok(Discovery {
        artists: discovery_artists(&all),
        // Blocked ones are left out by `filter`, so only what was heard or kept here.
        known: candidates(library)?
            .into_iter()
            .map(|c| c.track.video_id)
            .collect(),
    })
}

impl Discovery {
    /// Takes turns between the Artists' songs, leaving out the known ones.
    pub fn pick(&self, pages: Vec<Vec<Track>>, filter: &Filter) -> Vec<Track> {
        let mut seen = self.known.clone();
        let longest = pages.iter().map(Vec::len).max().unwrap_or(0);
        (0..longest)
            .flat_map(|i| pages.iter().filter_map(move |page| page.get(i)))
            .filter(|t| filter.allows(t) && seen.insert(t.video_id.clone()))
            .take(MIX_TRACKS)
            .cloned()
            .collect()
    }
}

impl LibraryRepo {
    /// Keeps a list as a Library playlist of its own.
    pub fn save_as_playlist(&self, name: &str, tracks: &[Track]) -> Result<Playlist> {
        let mut playlist = self.create_playlist(name)?;
        for track in tracks {
            playlist.track_count += u32::from(self.add_track(&playlist.id, track)?);
        }
        Ok(playlist)
    }
}

#[cfg(test)]
mod tests {
    use chrono::Utc;

    use super::*;
    use crate::history::tests::{repo, track};
    use crate::history::{History, Play};

    fn date(y: i32, m: u32, d: u32, h: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(y, m, d, h, 0, 0).unwrap()
    }

    fn play(library: &LibraryRepo, id: &str, at: DateTime<Utc>) {
        History::default()
            .record(
                library,
                &Play {
                    track: track(id, "A"),
                    started_at: at.timestamp_millis(),
                    listened_sec: 150,
                    finished: true,
                },
            )
            .unwrap();
    }

    fn none() -> Filter {
        Filter {
            blocks: vec![],
            skip_explicit: false,
        }
    }

    fn ids(tracks: &[Track]) -> Vec<&str> {
        tracks.iter().map(|t| t.video_id.as_str()).collect()
    }

    fn list<'a>(made: &'a SmartLists, id: &str) -> Option<&'a SmartList> {
        made.lists.iter().find(|m| m.id == id)
    }

    #[test]
    fn says_nothing_until_there_is_enough() {
        let (_dir, repo) = repo();
        play(&repo, "a", date(2026, 3, 1, 8));
        let made = smart_lists(&repo, &none(), date(2026, 3, 2, 8)).unwrap();
        assert!(made.lists.is_empty() && !made.discovery);
    }

    #[test]
    fn makes_the_lists_from_the_history() {
        let (_dir, repo) = repo();
        for (i, id) in ["a", "b", "c", "d", "e"].iter().enumerate() {
            play(&repo, id, date(2025, 6, 1 + i as u32, 8));
            play(&repo, id, date(2026, 3, 1 + i as u32, 20));
        }
        play(&repo, "e", date(2026, 3, 9, 20));

        let made = smart_lists(&repo, &none(), date(2026, 3, 10, 9)).unwrap();
        let daylist = list(&made, "daylist").unwrap();
        assert_eq!(daylist.part, Some("morning"));
        assert_eq!(daylist.tracks.len(), 5);
        for id in [
            "dailyMix",
            "monthFavourites",
            "bestAll",
            "best-2025",
            "best-2026",
        ] {
            assert!(list(&made, id).is_some(), "{id}");
        }
        assert_eq!(list(&made, "bestAll").unwrap().tracks[0].video_id, "e");
        assert!(made.discovery);
        // No morning listening in the evening list, and nothing forgotten yet.
        let evening = smart_lists(&repo, &none(), date(2026, 4, 10, 19)).unwrap();
        assert_eq!(list(&evening, "daylist").unwrap().tracks[0].video_id, "e");
        assert!(list(&evening, "monthFavourites").is_none());
    }

    #[test]
    fn leaves_out_blocked_snoozed_and_explicit_tracks() {
        let (_dir, repo) = repo();
        for id in ["a", "b", "c", "d", "e", "f", "g"] {
            play(&repo, id, date(2026, 3, 1, 8));
        }
        repo.block("track", "a", "A song", Some(30)).unwrap();
        repo.block("track", "b", "A song", None).unwrap();
        let filter = Filter {
            blocks: repo.blocks().unwrap(),
            skip_explicit: true,
        };
        let made = smart_lists(&repo, &filter, date(2026, 3, 2, 8)).unwrap();
        let mut best = ids(&list(&made, "bestAll").unwrap().tracks);
        best.sort_unstable();
        assert_eq!(best, ["c", "d", "e", "f", "g"]);
        assert!(!filter.allows(&Track {
            explicit: true,
            ..track("x", "A")
        }));

        repo.block("artist", "UCA", "A", None).unwrap();
        let filter = Filter {
            blocks: repo.blocks().unwrap(),
            skip_explicit: false,
        };
        let made = smart_lists(&repo, &filter, date(2026, 3, 2, 8)).unwrap();
        assert!(made.lists.is_empty() && !made.discovery);
    }

    #[test]
    fn forgotten_likes_need_a_long_enough_history() {
        let (_dir, repo) = repo();
        for id in ["a", "b", "c", "d", "e", "f"] {
            repo.toggle_liked(&track(id, "A")).unwrap();
        }
        // Liked now, so the lists are looked at from the future.
        let later = |days| Utc::now() + chrono::Duration::days(days);
        play(&repo, "a", Utc::now());
        assert!(list(
            &smart_lists(&repo, &none(), later(30)).unwrap(),
            "forgotten"
        )
        .is_none());
        play(&repo, "f", later(90));
        let made = smart_lists(&repo, &none(), later(100)).unwrap();
        let tracks = &list(&made, "forgotten").unwrap().tracks;
        assert_eq!(ids(tracks), ["b", "c", "d", "e", "a"]);
    }

    #[test]
    fn discovery_takes_turns_and_skips_what_is_known() {
        let (_dir, repo) = repo();
        for i in 0..5 {
            play(&repo, "heard", date(2026, 3, 1 + i, 8));
        }
        let found = discovery(&repo, &none()).unwrap();
        assert_eq!(found.artists, ["UCA"]);
        let page = |ids: &[&str]| ids.iter().map(|id| track(id, "A")).collect::<Vec<_>>();
        let picked = found.pick(vec![page(&["heard", "x", "y"]), page(&["z", "x"])], &none());
        assert_eq!(ids(&picked), ["z", "x", "y"]);
    }

    #[test]
    fn a_saved_list_is_an_ordinary_library_playlist() {
        let (_dir, repo) = repo();
        let saved = repo
            .save_as_playlist("Morning", &[track("a", "A"), track("b", "B")])
            .unwrap();
        assert_eq!(saved.track_count, 2);
        repo.remove_track(&saved.id, "a").unwrap();
        assert_eq!(ids(&repo.playlist(&saved.id).unwrap().tracks), ["b"]);
    }
}
