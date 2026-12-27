use std::sync::atomic::{AtomicUsize, Ordering};

use async_trait::async_trait;

use super::*;
use crate::history::tests::{repo, track};
use crate::spotify::Export;

/// Has every song but "Gone", and counts the searches.
#[derive(Default)]
struct Songbook {
    searches: AtomicUsize,
    offline: bool,
}

#[async_trait]
impl Songs for Songbook {
    async fn songs(&self, query: &str) -> Result<Vec<Track>> {
        self.searches.fetch_add(1, Ordering::SeqCst);
        if self.offline {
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
            cover: None,
        });
    }
    Library {
        lists: export.lists,
        sources,
        items: export.items,
        skipped: Vec::new(),
    }
}

fn ids(library: &LibraryRepo) -> Vec<String> {
    let liked = library.liked().unwrap();
    liked.into_iter().map(|t| t.video_id).collect()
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

#[test]
fn shows_everything_at_once_by_spotifys_own_names() {
    let (_dir, library) = repo();
    let read = || {
        let mut read = spotify(&[
            (Kind::Liked, "", true, &["B", "A", "Gone"]),
            (Kind::Playlist, "Road", true, &["C", "A"]),
            (Kind::Albums, "", true, &["Tides", "Dunes"]),
            (Kind::Artists, "", true, &["Ana"]),
        ]);
        read.items[0].cover = Some("https://i.scdn.co/image/b".into());
        read.items[0].album = Some("Wet".into());
        read.sources[1].cover = Some("https://i.scdn.co/image/road".into());
        read
    };
    assert_eq!(bring_in(&library, read()).unwrap(), 8);
    assert_eq!(titles(&library, "Liked Songs"), ["B", "A", "Gone"]);
    assert_eq!(titles(&library, "Road"), ["C", "A"]);
    let first = &library.liked().unwrap()[0];
    assert_eq!(first.video_id, "spotify:track:B");
    assert_eq!(first.album.as_ref().unwrap().title, "Wet");
    let covers: Vec<_> = library.playlists().unwrap();
    let covers: Vec<_> = covers.iter().map(|p| p.thumbnail_url.as_deref()).collect();
    let image = |name| Some(format!("https://i.scdn.co/image/{name}"));
    assert_eq!(covers, [image("b").as_deref(), image("road").as_deref()]);
    let albums = library.saved_albums().unwrap();
    let albums: Vec<_> = albums.iter().map(|a| a.title.as_str()).collect();
    assert_eq!(albums, ["Tides", "Dunes"]);
    assert_eq!(library.followed_artists().unwrap()[0].name, "Ana");

    assert_eq!(bring_in(&library, read()).unwrap(), 0);
}

#[tokio::test]
async fn a_song_is_looked_for_once_and_keeps_its_place() {
    let (_dir, library) = repo();
    let songs = Songbook::default();
    let read = || {
        spotify(&[
            (Kind::Liked, "", true, &["A", "B", "Gone"]),
            (Kind::Playlist, "Road", true, &["C", "B"]),
        ])
    };
    bring_in(&library, read()).unwrap();
    let play = crate::history::Play {
        track: library.liked().unwrap()[1].clone(),
        started_at: 1,
        listened_sec: 100,
        finished: true,
    };
    let history = crate::history::History::default();
    history.record(&library, &play).unwrap();
    for _ in 0..2 {
        let found = find(&library, &songs, "spotify:track:B").await.unwrap();
        assert_eq!(found.video_id, "id-B");
    }
    assert_eq!(songs.searches.load(Ordering::SeqCst), 1);
    assert_eq!(
        ids(&library),
        ["spotify:track:A", "id-B", "spotify:track:Gone"]
    );
    assert_eq!(titles(&library, "Road"), ["C", "B"]);
    // Whatever still has the old id plays the same video.
    assert_eq!(library.source_of("spotify:track:B").unwrap(), "id-B");
    let listens = library.listens(None, None).unwrap();
    assert_eq!(listens[0].track.video_id, "id-B");

    let gone = find(&library, &songs, "spotify:track:Gone").await;
    assert_eq!(gone.unwrap_err().code, Code::NotFound);
    let unknown = find(&library, &songs, "spotify:track:Z").await;
    assert_eq!(unknown.unwrap_err().code, Code::NotFound);
    assert_eq!(ids(&library).len(), 3);
    assert_eq!(bring_in(&library, read()).unwrap(), 0);
}

#[tokio::test]
async fn an_album_and_an_artist_are_found_when_opened() {
    let (_dir, library) = repo();
    let songs = Songbook::default();
    let read = [
        (Kind::Albums, "", true, &["Tides"][..]),
        (Kind::Artists, "", true, &["Ana"][..]),
    ];
    bring_in(&library, spotify(&read)).unwrap();
    find(&library, &songs, "spotify:Albums:Tides")
        .await
        .unwrap();
    find(&library, &songs, "spotify:Artists:Ana").await.unwrap();
    let albums = library.saved_albums().unwrap();
    assert_eq!(
        (albums.len(), albums[0].browse_id.as_str()),
        (1, "id-Tides")
    );
    let artists = library.followed_artists().unwrap();
    assert_eq!(
        (artists.len(), artists[0].channel_id.as_str()),
        (1, "id-Ana")
    );
}

#[tokio::test]
async fn a_song_the_playlist_already_has_is_not_there_twice() {
    let (_dir, library) = repo();
    let own = Track {
        title: "A".into(),
        ..track("id-A", "Ana")
    };
    library.toggle_liked(&own).unwrap();
    let read = spotify(&[(Kind::Liked, "", true, &["A", "B"])]);
    bring_in(&library, read).unwrap();
    find(&library, &Songbook::default(), "spotify:track:A")
        .await
        .unwrap();
    assert_eq!(ids(&library), ["id-A", "spotify:track:B"]);
}

#[tokio::test]
async fn a_download_goes_on_by_the_id_that_was_found() {
    let (_dir, library) = repo();
    bring_in(&library, spotify(&[(Kind::Liked, "", true, &["A"])])).unwrap();
    let liked = library.liked().unwrap();
    library.keep_tracks("track", &liked, false).unwrap();
    find(&library, &Songbook::default(), "spotify:track:A")
        .await
        .unwrap();
    let job = library.next_download(&HashSet::new()).unwrap().unwrap();
    assert_eq!(job.track.video_id, "id-A");
    assert!(library.drop_unkept().unwrap().is_empty());
    assert_eq!(library.downloads().unwrap().len(), 1);
}

#[tokio::test]
async fn what_the_user_took_out_stays_out() {
    let (_dir, library) = repo();
    let first = [
        (Kind::Liked, "", true, &["A", "B"][..]),
        (Kind::Playlist, "Road", true, &["A", "B"][..]),
        (Kind::Playlist, "Old", true, &["A"][..]),
    ];
    bring_in(&library, spotify(&first)).unwrap();
    find(&library, &Songbook::default(), "spotify:track:A")
        .await
        .unwrap();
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
    bring_in(&library, spotify(&later)).unwrap();
    assert_eq!(titles(&library, "Liked Songs"), ["B", "C"]);
    assert_eq!(titles(&library, "Road"), ["B", "C"]);
    assert_eq!(library.playlists().unwrap().len(), 2);
}

#[tokio::test]
async fn a_playlist_of_someone_else_follows_theirs() {
    let (_dir, library) = repo();
    let hits = |titles| spotify(&[(Kind::Playlist, "Hits", false, titles)]);
    bring_in(&library, hits(&["A", "B", "D"])).unwrap();
    find(&library, &Songbook::default(), "spotify:track:A")
        .await
        .unwrap();
    let id = library.playlists().unwrap()[1].id.clone();
    let mine = Track {
        title: "Mine".into(),
        ..track("mine", "Bo")
    };
    library.add_track(&id, &mine).unwrap();
    assert_eq!(bring_in(&library, hits(&["B", "C"])).unwrap(), 3);
    assert_eq!(titles(&library, "Hits"), ["B", "Mine", "C"]);
}

#[tokio::test]
async fn without_a_network_nothing_is_lost() {
    let (_dir, library) = repo();
    let songs = Songbook {
        offline: true,
        ..Songbook::default()
    };
    bring_in(&library, spotify(&[(Kind::Liked, "", true, &["A"])])).unwrap();
    let failed = find(&library, &songs, "spotify:track:A").await;
    assert_eq!(failed.unwrap_err().code, Code::Network);
    assert_eq!(ids(&library), ["spotify:track:A"]);
}

#[tokio::test]
async fn finds_what_was_only_shown_and_forgets_the_pages() {
    let (_dir, library) = repo();
    let songbook = Songbook::default();
    let uri = "spotify:track:mix";
    let unknown = find(&library, &songbook, uri).await.unwrap_err();
    assert_eq!(unknown.code, Code::NotFound);
    let ana = ["Ana".to_string()];
    library
        .remember_seen([
            (uri, "Mix", &ana[..], 60),
            ("spotify:album:new", "New", &ana[..], 0),
        ])
        .unwrap();
    let song = find(&library, &songbook, uri).await.unwrap();
    assert_eq!(song.video_id, "id-Mix");
    let album = find(&library, &songbook, "spotify:album:new")
        .await
        .unwrap();
    assert_eq!(album.video_id, "id-New");

    for key in [
        "home:spotify:vi",
        "playlist:spotify:playlist:1",
        "home:vi",
        "album:1",
    ] {
        library.cache_put(key, "[]").unwrap();
    }
    library.forget_spotify_pages().unwrap();
    let kept = |key: &str| library.cache_get(key, 60_000).unwrap().is_some();
    assert!(!kept("home:spotify:vi") && !kept("playlist:spotify:playlist:1"));
    assert!(kept("home:vi") && kept("album:1"));
}

#[test]
fn knows_which_of_spotifys_lists_the_library_has() {
    let (_dir, library) = repo();
    let read = spotify(&[
        (Kind::Playlist, "Road", true, &["One"]),
        (Kind::Albums, "", true, &["Tides"]),
    ]);
    bring_in(&library, read).unwrap();
    let copy = library.copy_of("Playlist Road").unwrap().unwrap();
    assert_eq!(library.playlist(&copy).unwrap().playlist.name, "Road");
    assert!(library.has_from_spotify("spotify:Albums:Tides").unwrap());
    // A song of a playlist is not something the Library shows by itself.
    assert!(!library.has_from_spotify("spotify:track:One").unwrap());
    library.delete_playlist(&copy).unwrap();
    assert_eq!(library.copy_of("Playlist Road").unwrap(), None);
}
