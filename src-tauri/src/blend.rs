//! Blend: a shared playlist and a taste-match score from two listeners' taste. Only a
//! `Summary` ever leaves a computer: top Artists and Tracks with relative weights, and
//! nothing about when or how often they were played. It goes through a Jam's room, or in a
//! file one gives to the other. See docs/adr/0015-blend.md.

use std::collections::{HashMap, HashSet};
use std::io::Read;

use serde::{Deserialize, Serialize};

use crate::error::{AppError, Code, Result};
use crate::library::LibraryRepo;
use crate::model::Track;
use crate::radio::source::interleave;
use crate::rules::candidates;
use crate::smart_lists::Filter;

pub const TOP_ARTISTS: usize = 30;
pub const TOP_TRACKS: usize = 50;
const BLEND_TRACKS: usize = 50;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Artist {
    pub name: String,
    /// 1 for the favourite.
    pub weight: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Favourite {
    pub track: Track,
    pub weight: f64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Summary {
    pub artists: Vec<Artist>,
    pub tracks: Vec<Favourite>,
}

/// Whose taste a Track of a Blend is from, in the order of its names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    Both,
    First,
    Second,
}

/// What both people see.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Blend {
    /// Taste match, 0 to 100.
    pub score: u8,
    pub names: [String; 2],
    pub tracks: Vec<Track>,
    /// One for each Track; empty from a Kumo before 0.2.1.
    #[serde(default)]
    pub sides: Vec<Side>,
    /// Artists both play, the most played first; empty from a Kumo before 0.2.1.
    #[serde(default)]
    pub shared: Vec<String>,
}

/// Marks a file as a taste summary, and how it is laid out.
const TASTE: &str = "kumo-taste";
const VERSION: u32 = 1;
/// A full summary is about 30 KB.
const MAX_FILE: u64 = 1024 * 1024;

/// A summary to give to a friend, with the name they see on the Blend.
#[derive(Debug, Serialize, Deserialize)]
struct TasteFile {
    format: String,
    version: u32,
    name: String,
    summary: Summary,
}

pub fn to_file(name: &str, summary: Summary) -> Result<String> {
    serde_json::to_string_pretty(&TasteFile {
        format: TASTE.into(),
        version: VERSION,
        name: crate::jam::clean_name(name),
        summary,
    })
    .map_err(|e| AppError::new(Code::Internal, e.to_string()))
}

/// The friend's name and taste. The file is a stranger's data, so it is cleaned like what
/// comes through a Jam.
pub fn from_file(source: impl Read) -> Result<(String, Summary)> {
    let wrong = || AppError::new(Code::Parse, "This is not a taste file from Kumo");
    let mut bytes = Vec::new();
    source.take(MAX_FILE + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_FILE {
        return Err(wrong());
    }
    let file: TasteFile = serde_json::from_slice(&bytes).map_err(|_| wrong())?;
    let summary = crate::jam::clean_summary(file.summary);
    if file.format != TASTE || file.version != VERSION || summary.tracks.is_empty() {
        return Err(wrong());
    }
    Ok((crate::jam::clean_name(&file.name), summary))
}

/// Heaviest first and then by key, so the same history gives the same summary.
fn top<T>(mut all: Vec<(String, f64, T)>, count: usize) -> Vec<(f64, T)> {
    all.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    all.truncate(count);
    let most = all.first().map_or(1.0, |a| a.1);
    all.into_iter()
        .map(|(_, weight, item)| (weight / most, item))
        .collect()
}

/// The user's side: counted listens and Likes since the taste was last reset.
pub fn summarize(library: &LibraryRepo, filter: &Filter) -> Result<Summary> {
    let since = library.taste_since()?;
    let mut tracks = Vec::new();
    let mut artists: HashMap<String, f64> = HashMap::new();
    for c in candidates(library)? {
        let liked = c.liked_at.is_some_and(|at| at > since);
        let weight =
            c.plays.iter().filter(|at| **at > since).count() as f64 + if liked { 3.0 } else { 0.0 };
        // The other person cannot play what is only on this computer (ADR-0019).
        let shareable = crate::origin::is_youtube(&c.track.video_id);
        if weight == 0.0 || !shareable || !filter.allows(&c.track) {
            continue;
        }
        if let Some(name) = c.track.artists.first() {
            *artists.entry(name.clone()).or_default() += weight;
        }
        tracks.push((c.track.video_id.clone(), weight, c.track));
    }
    if tracks.is_empty() {
        return Err(AppError::new(
            Code::InvalidInput,
            "Nothing listened to or liked yet",
        ));
    }
    let artists = artists
        .into_iter()
        .map(|(name, weight)| (name.clone(), weight, name))
        .collect();
    Ok(Summary {
        artists: top(artists, TOP_ARTISTS)
            .into_iter()
            .map(|(weight, name)| Artist { name, weight })
            .collect(),
        tracks: top(tracks, TOP_TRACKS)
            .into_iter()
            .map(|(weight, track)| Favourite { track, weight })
            .collect(),
    })
}

fn cosine<'a>(
    a: impl Iterator<Item = (&'a str, f64)>,
    b: impl Iterator<Item = (&'a str, f64)>,
) -> f64 {
    let a: HashMap<String, f64> = a.map(|(k, w)| (k.to_lowercase(), w)).collect();
    let b: HashMap<String, f64> = b.map(|(k, w)| (k.to_lowercase(), w)).collect();
    let size = |m: &HashMap<String, f64>| m.values().map(|w| w * w).sum::<f64>().sqrt();
    let shared: f64 = a.iter().filter_map(|(k, w)| b.get(k).map(|v| w * v)).sum();
    let scale = size(&a) * size(&b);
    if scale == 0.0 {
        0.0
    } else {
        shared / scale
    }
}

fn artist_key(track: &Track) -> Option<String> {
    track.artists.first().map(|a| a.to_lowercase())
}

/// Artists count for more than single Tracks. The playlist has what both know first, then
/// takes turns: Tracks by Artists the other also plays, then the rest of each side.
pub fn blend(names: [String; 2], a: &Summary, b: &Summary) -> Blend {
    fn artists(s: &Summary) -> impl Iterator<Item = (&str, f64)> {
        s.artists.iter().map(|x| (x.name.as_str(), x.weight))
    }
    fn tracks(s: &Summary) -> impl Iterator<Item = (&str, f64)> {
        s.tracks
            .iter()
            .map(|x| (x.track.video_id.as_str(), x.weight))
    }
    let score = 70.0 * cosine(artists(a), artists(b)) + 30.0 * cosine(tracks(a), tracks(b));

    let ids = |s: &Summary| -> HashSet<String> { tracks(s).map(|t| t.0.to_string()).collect() };
    let names_of =
        |s: &Summary| -> HashSet<String> { artists(s).map(|a| a.0.to_lowercase()).collect() };
    let (ours, theirs) = (ids(a), ids(b));
    let known = names_of(b);
    let shared_artists = artists(a)
        .filter(|x| known.contains(&x.0.to_lowercase()))
        .map(|x| x.0.to_string())
        .collect();
    let shared = a
        .tracks
        .iter()
        .filter(|t| theirs.contains(&t.track.video_id));
    let by_known = |from: &'_ Summary, other: HashSet<String>| -> Vec<Track> {
        from.tracks
            .iter()
            .filter(|t| artist_key(&t.track).is_some_and(|k| other.contains(&k)))
            .map(|t| t.track.clone())
            .collect()
    };
    let all = |s: &Summary| s.tracks.iter().map(|t| t.track.clone()).collect::<Vec<_>>();

    let mut picked: Vec<Track> = shared.map(|t| t.track.clone()).collect();
    picked.extend(interleave(vec![
        by_known(a, names_of(b)),
        by_known(b, names_of(a)),
    ]));
    picked.extend(interleave(vec![all(a), all(b)]));
    let mut seen = HashSet::new();
    picked.retain(|t| seen.insert(t.video_id.clone()));
    picked.truncate(BLEND_TRACKS);

    let sides = picked
        .iter()
        .map(
            |t| match (ours.contains(&t.video_id), theirs.contains(&t.video_id)) {
                (true, true) => Side::Both,
                (true, false) => Side::First,
                _ => Side::Second,
            },
        )
        .collect();
    Blend {
        score: score.round().clamp(0.0, 100.0) as u8,
        names,
        tracks: picked,
        sides,
        shared: shared_artists,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::tests::{repo, track};
    use crate::history::{History, Play};

    fn side(listened: &[(&str, &str)]) -> Summary {
        let (_dir, library) = repo();
        for (i, (id, artist)) in listened.iter().enumerate() {
            let play = Play {
                track: track(id, artist),
                started_at: crate::library::now() - 100 + i as i64,
                listened_sec: 150,
                finished: true,
            };
            History::default().record(&library, &play).unwrap();
        }
        let filter = Filter {
            blocks: vec![],
            skip_explicit: false,
        };
        summarize(&library, &filter).unwrap()
    }

    fn names() -> [String; 2] {
        ["An".into(), "Bo".into()]
    }

    #[test]
    fn a_track_only_on_this_computer_is_not_shared() {
        let mine = side(&[("a", "X"), ("local:1", "Y")]);
        let ids: Vec<_> = mine
            .tracks
            .iter()
            .map(|t| t.track.video_id.as_str())
            .collect();
        assert_eq!(ids, ["a"]);
    }

    #[test]
    fn a_summary_holds_relative_weights_and_no_times_or_counts() {
        let mine = side(&[("a", "X"), ("a", "X"), ("b", "Y")]);
        assert_eq!(mine.artists[0].name, "X");
        assert_eq!((mine.artists[0].weight, mine.artists[1].weight), (1.0, 0.5));
        let sent = serde_json::to_string(&mine).unwrap();
        for raw in ["startedAt", "started_at", "listened", "plays"] {
            assert!(!sent.contains(raw), "{raw}");
        }
    }

    #[test]
    fn has_nothing_to_say_without_history_or_likes() {
        let (_dir, library) = repo();
        let filter = Filter {
            blocks: vec![],
            skip_explicit: false,
        };
        assert!(summarize(&library, &filter).is_err());
    }

    #[test]
    fn scores_the_match_and_puts_what_is_shared_first() {
        let an = side(&[("shared", "Both"), ("an1", "Both"), ("an2", "Only An")]);
        let bo = side(&[("shared", "Both"), ("bo1", "Both"), ("bo2", "Only Bo")]);
        let made = blend(names(), &an, &bo);
        let ids: Vec<_> = made.tracks.iter().map(|t| t.video_id.as_str()).collect();
        assert_eq!(ids, ["shared", "an1", "bo1", "an2", "bo2"]);
        use Side::{Both, First, Second};
        assert_eq!(made.sides, [Both, First, Second, First, Second]);
        assert_eq!(made.shared, ["Both"]);
        assert!((50..90).contains(&made.score), "{}", made.score);
        assert_eq!(blend(names(), &an, &an).score, 100);
        let stranger = side(&[("z", "Nobody")]);
        assert_eq!(blend(names(), &an, &stranger).score, 0);
    }

    #[test]
    fn a_taste_file_goes_from_one_computer_to_the_other() {
        let mine = side(&[("a", "X"), ("b", "Y")]);
        let file = to_file(" Thảo ", mine.clone()).unwrap();
        assert_eq!(
            from_file(file.as_bytes()).unwrap(),
            ("Thảo".to_string(), mine)
        );
    }

    #[test]
    fn a_file_that_is_not_a_taste_file_is_refused() {
        let good = to_file("Bo", side(&[("a", "X")])).unwrap();
        let too_large = " ".repeat(MAX_FILE as usize + 1);
        for bad in [
            "",
            "hello",
            "{}",
            &good.replace(TASTE, "other"),
            &good.replace("\"version\": 1", "\"version\": 2"),
            // An id that no video has leaves nothing to blend.
            &good.replace("\"a\"", "\"../a\""),
            &too_large,
        ] {
            assert_eq!(from_file(bad.as_bytes()).unwrap_err().code, Code::Parse);
        }
    }
}
