//! Radio, autoplay and suggestions. The source gives candidates; blocks, Snoozes and the
//! explicit setting are applied here, once, and the listener's taste orders what is left.

pub mod commands;
pub mod source;
pub mod taste;

use std::collections::HashSet;

use chrono::{DateTime, TimeZone};

use crate::error::{AppError, Code, Result};
use crate::library::LibraryRepo;
use crate::model::Track;
use crate::origin::is_youtube;
use crate::rules::candidates;
use crate::smart_lists::Filter;
use source::{interleave, Seed, Suggestions};
use taste::{artist_name, Taste};

pub const MAX_SEEDS: usize = 5;
const RADIO_TRACKS: usize = 50;
/// A list short of one kind is topped up with the other to this length.
const SHORTEST: usize = 20;
/// Tracks of a list that suggestions for it are based on.
const ENHANCE_SEEDS: usize = 3;

/// What is known about the listener when candidates come in.
pub struct Listener {
    pub filter: Filter,
    taste: Taste,
    /// Everything heard or kept.
    kept: Vec<Track>,
}

impl Listener {
    pub fn load<Tz: TimeZone>(
        library: &LibraryRepo,
        skip_explicit: bool,
        now: DateTime<Tz>,
    ) -> Result<Self> {
        let blocks = library.blocks()?;
        let taste = Taste::learn(library, &blocks, now)?;
        Ok(Self {
            filter: Filter {
                blocks,
                skip_explicit,
            },
            taste,
            kept: candidates(library)?.into_iter().map(|c| c.track).collect(),
        })
    }

    /// Allowed, not in `exclude`, each once, best first.
    fn pick(&self, tracks: Vec<Track>, exclude: &HashSet<String>) -> Vec<Track> {
        let allowed = tracks
            .into_iter()
            .filter(|t| !exclude.contains(&t.video_id) && self.filter.allows(t))
            .collect();
        self.taste.rank(allowed)
    }
}

fn set(ids: &[String]) -> HashSet<String> {
    ids.iter().cloned().collect()
}

/// A radio from one seed. Autoplay is this from the last Track of the Queue.
pub async fn radio(
    source: &dyn Suggestions,
    seed: &Seed,
    listener: &Listener,
    exclude: &[String],
) -> Result<Vec<Track>> {
    // A radio comes from YouTube Music, which knows only its own ids.
    if !seed.is_known_to_youtube() {
        return Ok(Vec::new());
    }
    let mut exclude = set(exclude);
    if let Seed::Track { video_id } = seed {
        exclude.insert(video_id.clone());
    }
    let mut tracks = listener.pick(source.similar(seed).await?, &exclude);
    tracks.truncate(RADIO_TRACKS);
    Ok(tracks)
}

/// The candidates of several seeds in turn; fails only when none answers.
async fn gather(source: &dyn Suggestions, seeds: &[Seed]) -> Result<Vec<Track>> {
    let mut lists = Vec::new();
    let mut failure = None;
    for seed in seeds {
        match source.similar(seed).await {
            Ok(list) => lists.push(list),
            Err(e) => failure = Some(e),
        }
    }
    match failure {
        Some(e) if lists.is_empty() => Err(e),
        _ => Ok(interleave(lists)),
    }
}

/// `new` out of every hundred are Tracks never heard or kept, spread evenly.
fn blend_familiar(familiar: Vec<Track>, new: Vec<Track>, percent_new: u8) -> Vec<Track> {
    let percent = usize::from(percent_new.min(100));
    let wanted_new = (RADIO_TRACKS * percent + 50) / 100;
    let mut take_new = new.len().min(wanted_new);
    let mut take_familiar = familiar.len().min(RADIO_TRACKS - wanted_new);
    let short = SHORTEST.saturating_sub(take_new + take_familiar);
    let more = short.min(new.len() - take_new);
    take_new += more;
    take_familiar += (short - more).min(familiar.len() - take_familiar);

    let total = take_new + take_familiar;
    let mut familiar = familiar.into_iter().take(take_familiar);
    let mut new = new.into_iter().take(take_new);
    (0..total)
        .filter_map(|i| {
            if (i + 1) * take_new / total > i * take_new / total {
                new.next()
            } else {
                familiar.next()
            }
        })
        .collect()
}

/// The Radio builder: up to five seeds, and how far to stray from what is known.
pub async fn build(
    source: &dyn Suggestions,
    seeds: &[Seed],
    percent_new: u8,
    listener: &Listener,
) -> Result<Vec<Track>> {
    if !(1..=MAX_SEEDS).contains(&seeds.len()) {
        return Err(AppError::new(
            Code::InvalidInput,
            "Choose one to five seeds",
        ));
    }
    let seeds: Vec<Seed> = seeds
        .iter()
        .filter(|s| s.is_known_to_youtube())
        .cloned()
        .collect();
    let found = gather(source, &seeds).await?;
    let artists: HashSet<String> = found
        .iter()
        .filter_map(|t| t.artists.first())
        .map(|a| artist_name(a))
        .collect();
    let known: HashSet<String> = listener.kept.iter().map(|t| t.video_id.clone()).collect();
    let (mut familiar, new): (Vec<_>, Vec<_>) =
        found.into_iter().partition(|t| known.contains(&t.video_id));
    // A radio holds little of the listener's own music; add theirs by the same Artists.
    familiar.extend(
        listener
            .kept
            .iter()
            .filter(|t| {
                t.artists
                    .first()
                    .is_some_and(|a| artists.contains(&artist_name(a)))
            })
            .cloned(),
    );
    let none = HashSet::new();
    Ok(blend_familiar(
        listener.pick(familiar, &none),
        listener.pick(new, &none),
        percent_new,
    ))
}

/// Up to `count` Tracks that suit `tracks` and are not in it.
pub async fn enhance(
    source: &dyn Suggestions,
    tracks: &[Track],
    count: usize,
    listener: &Listener,
) -> Result<Vec<Track>> {
    let known: Vec<&Track> = tracks.iter().filter(|t| is_youtube(&t.video_id)).collect();
    if known.is_empty() || count == 0 {
        return Ok(Vec::new());
    }
    let step = known.len().div_ceil(ENHANCE_SEEDS);
    let seeds: Vec<Seed> = known
        .iter()
        .step_by(step)
        .map(|t| Seed::Track {
            video_id: t.video_id.clone(),
        })
        .collect();
    let exclude = tracks.iter().map(|t| t.video_id.clone()).collect();
    let mut found = listener.pick(gather(source, &seeds).await?, &exclude);
    found.truncate(count.min(RADIO_TRACKS));
    Ok(found)
}

#[cfg(test)]
mod tests;
