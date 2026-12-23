use std::collections::HashMap;

use async_trait::async_trait;
use chrono::Utc;

use super::source::Category;
use super::*;
use crate::history::tests::{repo, track};
use crate::history::{History, Play};

/// Answers each seed with its list; an unlisted seed is a network error.
#[derive(Default)]
struct Fake(HashMap<String, Vec<Track>>);

impl Fake {
    fn with(mut self, id: &str, tracks: Vec<Track>) -> Self {
        self.0.insert(id.into(), tracks);
        self
    }
}

#[async_trait]
impl Suggestions for Fake {
    async fn similar(&self, seed: &Seed) -> Result<Vec<Track>> {
        let id = match seed {
            Seed::Track { video_id } => video_id,
            Seed::Artist { channel_id } => channel_id,
            Seed::Album { browse_id } => browse_id,
            Seed::Category { params } => params,
        };
        self.0
            .get(id)
            .cloned()
            .ok_or_else(|| AppError::new(Code::Network, "offline"))
    }

    async fn categories(&self) -> Result<Vec<Category>> {
        Ok(vec![])
    }
}

fn seed(id: &str) -> Seed {
    Seed::Track {
        video_id: id.into(),
    }
}

fn tracks(ids: &[&str]) -> Vec<Track> {
    ids.iter().map(|id| track(id, id)).collect()
}

fn ids(tracks: &[Track]) -> Vec<&str> {
    tracks.iter().map(|t| t.video_id.as_str()).collect()
}

fn listener(library: &LibraryRepo, skip_explicit: bool) -> Listener {
    Listener::load(library, skip_explicit, Utc::now()).unwrap()
}

#[tokio::test]
async fn a_radio_leaves_out_the_seed_the_queue_and_what_is_not_wanted() {
    let (_dir, library) = repo();
    library.block("track", "blocked", "B", None).unwrap();
    library.block("track", "snoozed", "S", Some(30)).unwrap();
    library.block("artist", "UCbanned", "banned", None).unwrap();
    let mut found = tracks(&[
        "seed", "a", "blocked", "snoozed", "banned", "queued", "b", "a",
    ]);
    found.push(Track {
        explicit: true,
        ..track("rude", "R")
    });
    let source = Fake::default().with("seed", found);

    let radio_of = |explicit| {
        let listener = listener(&library, explicit);
        let source = &source;
        async move {
            radio(source, &seed("seed"), &listener, &["queued".into()])
                .await
                .unwrap()
        }
    };
    assert_eq!(ids(&radio_of(true).await), ["a", "b"]);
    assert_eq!(ids(&radio_of(false).await), ["a", "b", "rude"]);

    let offline = radio(&source, &seed("gone"), &listener(&library, false), &[]).await;
    assert_eq!(offline.unwrap_err().code, Code::Network);
}

#[tokio::test]
async fn the_builder_takes_one_to_five_seeds_and_survives_one_failing() {
    let (_dir, library) = repo();
    let listener = listener(&library, false);
    let source = Fake::default()
        .with("x", tracks(&["a", "b"]))
        .with("y", tracks(&["c"]));
    for bad in [vec![], vec![seed("x"); 6]] {
        let error = build(&source, &bad, 50, &listener).await.unwrap_err();
        assert_eq!(error.code, Code::InvalidInput);
    }
    let made = build(
        &source,
        &[seed("x"), seed("gone"), seed("y")],
        100,
        &listener,
    )
    .await
    .unwrap();
    assert_eq!(ids(&made), ["a", "c", "b"]);
    let failed = build(&source, &[seed("gone")], 100, &listener).await;
    assert_eq!(failed.unwrap_err().code, Code::Network);
}

#[tokio::test]
async fn the_slider_sets_the_share_of_new_tracks() {
    let (_dir, library) = repo();
    let history = History::default();
    // Forty known Tracks by the Artist the radio plays.
    for i in 0..40 {
        let play = Play {
            track: track(&format!("old{i}"), "A"),
            started_at: crate::library::now() - 1000 + i,
            listened_sec: 200,
            finished: true,
        };
        history.record(&library, &play).unwrap();
    }
    let new: Vec<Track> = (0..60).map(|i| track(&format!("new{i}"), "A")).collect();
    let source = Fake::default().with("x", new);
    let listener = listener(&library, false);
    let new_of = |percent| {
        let (source, listener) = (&source, &listener);
        async move {
            let made = build(source, &[seed("x")], percent, listener)
                .await
                .unwrap();
            let new = made
                .iter()
                .filter(|t| t.video_id.starts_with("new"))
                .count();
            (new, made.len() - new)
        }
    };
    assert_eq!(new_of(0).await, (0, 40));
    assert_eq!(new_of(30).await, (15, 35));
    assert_eq!(new_of(80).await, (40, 10));
    assert_eq!(new_of(100).await, (50, 0));
}

#[tokio::test]
async fn enhance_suggests_tracks_that_are_not_in_the_list() {
    let (_dir, library) = repo();
    let listener = listener(&library, false);
    let source = Fake::default()
        .with("a", tracks(&["b", "x", "y"]))
        .with("c", tracks(&["x", "z"]));
    let list = tracks(&["a", "b", "c"]);
    let found = enhance(&source, &list, 2, &listener).await.unwrap();
    assert_eq!(ids(&found), ["x", "z"]);
    assert!(enhance(&source, &[], 2, &listener)
        .await
        .unwrap()
        .is_empty());
}

#[tokio::test]
async fn a_track_that_is_not_on_youtube_seeds_nothing_there() {
    let (_dir, library) = repo();
    let listener = listener(&library, false);
    // The source would answer for it, so an empty result means it was never asked.
    let source = Fake::default()
        .with("local:1", tracks(&["x"]))
        .with("seed", tracks(&["y"]));

    let alone = radio(&source, &seed("local:1"), &listener, &[])
        .await
        .unwrap();
    assert!(alone.is_empty());
    let built = build(&source, &[seed("local:1"), seed("seed")], 100, &listener)
        .await
        .unwrap();
    assert_eq!(ids(&built), ["y"]);
    let more = enhance(&source, &tracks(&["local:1"]), 3, &listener)
        .await
        .unwrap();
    assert!(more.is_empty());
}
