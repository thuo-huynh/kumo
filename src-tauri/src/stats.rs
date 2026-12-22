//! Listening statistics, all of them worked out from the history.

use std::collections::{BTreeSet, HashMap};
use std::hash::Hash;

use chrono::{Datelike, TimeZone, Timelike};
use serde::Serialize;

use crate::error::Result;
use crate::library::LibraryRepo;
use crate::model::Track;

const TOP: usize = 10;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TopTrack {
    pub track: Track,
    pub plays: u32,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TopArtist {
    pub name: String,
    pub id: Option<String>,
    pub plays: u32,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TopAlbum {
    pub title: String,
    pub browse_id: Option<String>,
    pub thumbnail_url: Option<String>,
    pub plays: u32,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Stats {
    /// Listens that counted; every ranking and the heatmap are made of these.
    pub plays: u32,
    /// All the time heard, skipped Tracks included.
    pub listened_sec: u64,
    pub tracks: Vec<TopTrack>,
    pub artists: Vec<TopArtist>,
    pub albums: Vec<TopAlbum>,
    /// Plays by day, Monday first, and by hour of the day.
    pub heatmap: [[u32; 24]; 7],
    /// The years with anything in them, whatever the range asked for.
    pub years: Vec<i32>,
}

/// Counts by key, keeping the latest value seen for each.
struct Tally<K, V>(HashMap<K, (V, u32)>);

impl<K: Hash + Eq + Ord + Clone, V> Tally<K, V> {
    fn new() -> Self {
        Self(HashMap::new())
    }

    fn add(&mut self, key: K, value: V) {
        let entry = self.0.entry(key).or_insert_with(|| (value, 0));
        entry.1 += 1;
    }

    /// The most played first; equal ones by key, so the order is stable.
    fn top(self) -> impl Iterator<Item = (V, u32)> {
        let mut all: Vec<_> = self.0.into_iter().collect();
        all.sort_by(|a, b| b.1 .1.cmp(&a.1 .1).then_with(|| a.0.cmp(&b.0)));
        all.into_iter().take(TOP).map(|(_, v)| v)
    }
}

pub fn compute<Tz: TimeZone>(
    library: &LibraryRepo,
    from: Option<i64>,
    to: Option<i64>,
    zone: &Tz,
) -> Result<Stats> {
    let local = |ms: i64| zone.timestamp_millis_opt(ms).single();
    let mut tracks = Tally::new();
    let mut artists = Tally::new();
    let mut albums = Tally::new();
    let mut heatmap = [[0u32; 24]; 7];
    let (mut plays, mut listened_sec) = (0, 0);
    for listen in library.listens(from, to)? {
        listened_sec += u64::from(listen.listened_sec);
        if !listen.counted {
            continue;
        }
        plays += 1;
        if let Some(at) = local(listen.started_at) {
            heatmap[at.weekday().num_days_from_monday() as usize][at.hour() as usize] += 1;
        }
        let t = listen.track;
        for (i, name) in t.artists.iter().enumerate() {
            // The channel id a Track carries is its first Artist's.
            let id = t.artist_id.clone().filter(|_| i == 0);
            artists.add(name.clone(), (name.clone(), id));
        }
        if let Some(album) = &t.album {
            let key = album.browse_id.clone().unwrap_or_else(|| {
                format!(
                    "{}\u{1f}{}",
                    album.title,
                    t.artists.first().map_or("", String::as_str)
                )
            });
            albums.add(key, (album.clone(), t.thumbnail_url.clone()));
        }
        tracks.add(t.video_id.clone(), t);
    }
    let years: BTreeSet<i32> = library
        .listens(None, None)?
        .iter()
        .filter(|l| l.counted)
        .filter_map(|l| local(l.started_at).map(|at| at.year()))
        .collect();
    Ok(Stats {
        plays,
        listened_sec,
        tracks: tracks
            .top()
            .map(|(track, plays)| TopTrack { track, plays })
            .collect(),
        artists: artists
            .top()
            .map(|((name, id), plays)| TopArtist { name, id, plays })
            .collect(),
        albums: albums
            .top()
            .map(|((album, thumbnail_url), plays)| TopAlbum {
                title: album.title,
                browse_id: album.browse_id,
                thumbnail_url,
                plays,
            })
            .collect(),
        heatmap,
        years: years.into_iter().collect(),
    })
}

#[cfg(test)]
mod tests {
    use chrono::{FixedOffset, Utc};

    use super::*;
    use crate::history::tests::{repo, track};
    use crate::history::{History, Play};
    use crate::model::AlbumRef;

    fn at(y: i32, m: u32, d: u32, h: u32) -> i64 {
        Utc.with_ymd_and_hms(y, m, d, h, 0, 0)
            .unwrap()
            .timestamp_millis()
    }

    fn record(library: &LibraryRepo, track: Track, started_at: i64, listened_sec: u32) {
        History::default()
            .record(
                library,
                &Play {
                    track,
                    started_at,
                    listened_sec,
                    finished: false,
                },
            )
            .unwrap();
    }

    #[test]
    fn ranks_what_counted_and_adds_up_all_the_time_heard() {
        let (_dir, repo) = repo();
        let on_album = |id: &str, artist: &str| Track {
            album: Some(AlbumRef {
                browse_id: Some("MPRE1".into()),
                title: "Record".into(),
            }),
            ..track(id, artist)
        };
        // 2025-12-31 is a Wednesday, 2026-01-05 a Monday.
        record(&repo, track("old", "A"), at(2025, 12, 31, 23), 150);
        record(&repo, on_album("x", "A"), at(2026, 1, 5, 8), 150);
        record(&repo, on_album("x", "A"), at(2026, 1, 5, 9), 150);
        record(&repo, on_album("y", "B"), at(2026, 1, 5, 10), 150);
        record(&repo, track("skipped", "C"), at(2026, 1, 5, 11), 10);

        let stats = compute(&repo, Some(at(2026, 1, 1, 0)), None, &Utc).unwrap();
        assert_eq!((stats.plays, stats.listened_sec), (3, 460));
        let ids: Vec<_> = stats
            .tracks
            .iter()
            .map(|t| (t.track.video_id.as_str(), t.plays))
            .collect();
        assert_eq!(ids, [("x", 2), ("y", 1)]);
        assert_eq!(
            (stats.artists[0].name.as_str(), stats.artists[0].plays),
            ("A", 2)
        );
        assert_eq!(stats.artists[0].id.as_deref(), Some("UCA"));
        assert_eq!(
            (stats.albums[0].title.as_str(), stats.albums[0].plays),
            ("Record", 3)
        );
        assert_eq!(stats.heatmap[0][8], 1);
        assert_eq!(stats.heatmap.iter().flatten().sum::<u32>(), 3);
        assert_eq!(stats.years, [2025, 2026]);

        // The hour and the year are the listener's, not Greenwich's.
        let east = FixedOffset::east_opt(7 * 3600).unwrap();
        let stats = compute(&repo, None, None, &east).unwrap();
        assert_eq!(stats.heatmap[3][6], 1);
        assert_eq!(stats.years, [2026]);
    }

    #[test]
    fn is_empty_without_history() {
        let (_dir, repo) = repo();
        let stats = compute(&repo, None, None, &Utc).unwrap();
        assert_eq!(stats.plays, 0);
        assert!(stats.tracks.is_empty() && stats.years.is_empty());
    }
}
