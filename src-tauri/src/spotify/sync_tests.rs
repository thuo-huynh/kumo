use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Mutex;

use async_trait::async_trait;

use super::*;
use crate::history::tests::{repo, track};
use crate::spotify::Export;

/// Has every song but "Gone", and counts the searches.
#[derive(Default)]
struct Songbook {
    searches: AtomicUsize,
    /// Goes offline after this many searches; 0 never does.
    offline_after: usize,
}

#[async_trait]
impl Songs for Songbook {
    async fn songs(&self, query: &str) -> Result<Vec<Track>> {
        let n = self.searches.fetch_add(1, Ordering::SeqCst) + 1;
        if self.offline_after != 0 && n > self.offline_after {
            return Err(AppError::new(Code::Network, "offline"));
        }
        let title = query.trim_end_matches(" Ana");
        let found = (title != "Gone").then(|| Track {
            title: title.into(),
            ..track(&format!("id-{title}"), "Ana")
        });
        Ok(found.into_iter().collect())
    }
    async fn by_id(&self, _: &str) -> Result<Track> {
        unreachable!()
    }
    async fn albums(&self, query: &str) -> Result<Vec<Track>> {
        self.songs(query).await
    }
    async fn artists(&self, query: &str) -> Result<Vec<Track>> {
        self.songs(query).await
    }
}

struct Seen {
    progress: Mutex<Vec<(usize, usize)>>,
    changes: AtomicUsize,
    on: AtomicBool,
}

impl Default for Seen {
    fn default() -> Self {
        Self {
            progress: Mutex::default(),
            changes: AtomicUsize::default(),
            on: AtomicBool::new(true),
        }
    }
}

impl Watch for Seen {
    fn progress(&self, done: usize, total: usize) {
        self.progress.lock().unwrap().push((done, total));
    }
    fn changed(&self) {
        self.changes.fetch_add(1, Ordering::SeqCst);
    }
    fn wanted(&self) -> bool {
        self.on.load(Ordering::SeqCst)
    }
}

fn spotify(lists: &[(Kind, &str, bool, &[&str])]) -> Library {
    let mut export = Export::default();
    let mut sources = Vec::new();
    for (kind, name, own, titles) in lists {
        let entries = titles.iter().map(|title| {
            let item = Item {
                title: title.to_string(),
                artists: vec!["Ana".into()],
                ..Item::default()
            };
            (format!("spotify:{kind:?}:{title}"), item)
        });
        // Songs are the same ones in every list.
        let entries = entries.map(|(uri, item)| match kind {
            Kind::Liked | Kind::Playlist => (format!("spotify:track:{}", item.title), item),
            _ => (uri, item),
        });
        export.add(*kind, name.to_string(), entries.collect());
        sources.push(Source {
            address: format!("{kind:?} {name}"),
            follows: *kind == Kind::Playlist && !own,
        });
    }
    Library {
        lists: export.lists,
        sources,
        items: export.items,
        skipped: Vec::new(),
    }
}

async fn sync(library: &LibraryRepo, songs: &Songbook, read: Library) -> Result<Seen> {
    let seen = Seen::default();
    run(library, songs, read, Duration::ZERO, &seen).await?;
    Ok(seen)
}

fn titles(library: &LibraryRepo, name: &str) -> Vec<String> {
    let playlists = library.playlists().unwrap();
    let id = playlists
        .iter()
        .find(|p| p.name == name)
        .unwrap()
        .id
        .clone();
    let tracks = library.playlist(&id).unwrap().tracks;
    tracks.into_iter().map(|t| t.title).collect()
}

#[tokio::test]
async fn brings_everything_in_without_asking_and_only_once() {
    let (_dir, library) = repo();
    let songs = Songbook::default();
    let read = || {
        spotify(&[
            (Kind::Liked, "", true, &["B", "A", "Gone"]),
            (Kind::Playlist, "Road", true, &["C", "A"]),
            (Kind::Albums, "", true, &["Tides"]),
            (Kind::Artists, "", true, &["Ana"]),
        ])
    };
    let seen = sync(&library, &songs, read()).await.unwrap();
    assert_eq!(titles(&library, "Liked Songs"), ["B", "A"]);
    assert_eq!(titles(&library, "Road"), ["C", "A"]);
    assert_eq!(library.saved_albums().unwrap().len(), 1);
    assert_eq!(library.followed_artists().unwrap().len(), 1);
    assert_eq!(songs.searches.load(Ordering::SeqCst), 6);
    assert_eq!(seen.progress.lock().unwrap().last(), Some(&(6, 6)));
    assert_eq!(seen.changes.load(Ordering::SeqCst), 4);

    let seen = sync(&library, &songs, read()).await.unwrap();
    assert_eq!(songs.searches.load(Ordering::SeqCst), 6);
    assert_eq!(seen.changes.load(Ordering::SeqCst), 0);
    assert_eq!(library.playlists().unwrap().len(), 2);
}

#[tokio::test]
async fn what_the_user_took_out_stays_out() {
    let (_dir, library) = repo();
    let songs = Songbook::default();
    let first = [
        (Kind::Liked, "", true, &["A", "B"][..]),
        (Kind::Playlist, "Road", true, &["A", "B"][..]),
        (Kind::Playlist, "Old", true, &["A"][..]),
    ];
    sync(&library, &songs, spotify(&first)).await.unwrap();
    let playlists = library.playlists().unwrap();
    let named = |name: &str| {
        playlists
            .iter()
            .find(|p| p.name == name)
            .unwrap()
            .id
            .clone()
    };
    library.toggle_liked(&library.liked().unwrap()[0]).unwrap();
    library.remove_track(&named("Road"), "id-A").unwrap();
    library.delete_playlist(&named("Old")).unwrap();

    let later = [
        (Kind::Liked, "", true, &["C", "A", "B"][..]),
        // Gone from the user's own playlist on Spotify, it stays in Kumo.
        (Kind::Playlist, "Road", true, &["A", "C"][..]),
        (Kind::Playlist, "Old", true, &["A", "C"][..]),
    ];
    sync(&library, &songs, spotify(&later)).await.unwrap();
    assert_eq!(titles(&library, "Liked Songs"), ["B", "C"]);
    assert_eq!(titles(&library, "Road"), ["B", "C"]);
    assert_eq!(library.playlists().unwrap().len(), 2);
}

#[tokio::test]
async fn a_playlist_of_someone_else_follows_theirs() {
    let (_dir, library) = repo();
    let songs = Songbook::default();
    let hits = |titles| spotify(&[(Kind::Playlist, "Hits", false, titles)]);
    sync(&library, &songs, hits(&["A", "B"])).await.unwrap();
    let id = library.playlists().unwrap()[1].id.clone();
    let mine = Track {
        title: "Mine".into(),
        ..track("mine", "Bo")
    };
    library.add_track(&id, &mine).unwrap();
    let seen = sync(&library, &songs, hits(&["B", "C"])).await.unwrap();
    assert_eq!(titles(&library, "Hits"), ["B", "Mine", "C"]);
    assert!(seen.changes.load(Ordering::SeqCst) > 0);
}

#[tokio::test]
async fn carries_on_where_the_network_failed() {
    let (_dir, library) = repo();
    let songs = Songbook {
        offline_after: 2,
        ..Songbook::default()
    };
    let read = || spotify(&[(Kind::Liked, "", true, &["A", "B", "C"])]);
    let failed = sync(&library, &songs, read()).await;
    assert_eq!(failed.err().unwrap().code, Code::Network);
    assert_eq!(titles(&library, "Liked Songs"), ["A", "B"]);
    let songs = Songbook::default();
    sync(&library, &songs, read()).await.unwrap();
    assert_eq!(songs.searches.load(Ordering::SeqCst), 1);
    assert_eq!(titles(&library, "Liked Songs"), ["A", "B", "C"]);
}

#[tokio::test]
async fn stops_when_the_user_signs_out_and_leaves_an_open_import_alone() {
    let (_dir, library) = repo();
    let import = library.start_import("Road", vec![Item::default()]).unwrap();
    let seen = Seen::default();
    seen.on.store(false, Ordering::SeqCst);
    let songs = Songbook::default();
    let read = spotify(&[(Kind::Liked, "", true, &["A"])]);
    run(&library, &songs, read, Duration::ZERO, &seen)
        .await
        .unwrap();
    assert!(library.liked().unwrap().is_empty());
    let read = spotify(&[(Kind::Liked, "", true, &["A"])]);
    sync(&library, &songs, read).await.unwrap();
    assert_eq!(library.current_import().unwrap().unwrap().id, import.id);
}
