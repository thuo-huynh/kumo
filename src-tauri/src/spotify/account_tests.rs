use std::sync::atomic::{AtomicUsize, Ordering};

use super::*;
use crate::model::{CatalogItem, HomeShelf};
use crate::premium::Vault;
use crate::settings::Language;

const COOKIE: &str = "AQAabcdefghijklmnopqrstuvwxyz0123456789-_AQAx";
const NEW_HASH: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

struct FakeVault(bool);

impl Vault for FakeVault {
    fn available(&self) -> bool {
        self.0
    }
    fn seal(&self, plain: &[u8]) -> Result<Vec<u8>> {
        Ok(plain.iter().map(|b| b ^ 0x5a).collect())
    }
    fn open(&self, sealed: &[u8]) -> Result<Vec<u8>> {
        self.seal(sealed)
    }
}

/// Spotify, as far as Kumo asks it.
#[derive(Default)]
struct Fake {
    /// Which number of secret it takes; 0 takes any.
    secret: u64,
    /// The status of a token request it turns down.
    refuses: Option<u16>,
    anonymous: bool,
    /// The hash of `libraryV3` it retired.
    retired: bool,
    /// Answers "too much" and "token ended" this many times.
    busy: AtomicUsize,
    ended: AtomicUsize,
    minted: AtomicUsize,
    /// A playlist it does not give.
    closed: bool,
}

fn reply(status: u16, body: Value) -> Result<Reply> {
    Ok(Reply {
        status,
        body: body.to_string(),
        wait: None,
    })
}

fn take(counter: &AtomicUsize) -> bool {
    let left = counter.load(Ordering::SeqCst);
    counter.store(left.saturating_sub(1), Ordering::SeqCst);
    left > 0
}

fn track(n: usize) -> Value {
    json!({
        "__typename": "Track",
        "uri": format!("spotify:track:{n}"),
        "name": format!("Song {n}"),
        "trackDuration": { "totalMilliseconds": 61_900 },
        "artists": { "items": [{ "profile": { "name": "Ana" } }, { "profile": { "name": "Bo" } }] },
        "contentRating": { "label": "EXPLICIT" },
        "albumOfTrack": { "name": "Tides", "coverArt": { "sources": [
            { "url": "https://i.scdn.co/image/640", "width": 640 },
            { "url": "https://i.scdn.co/image/64", "width": 64 },
            { "url": "https://i.scdn.co/image/300", "width": 300 },
        ] } },
    })
}

fn playlist(uri: &str, name: &str, owner: &str) -> Value {
    json!({ "item": { "data": {
        "__typename": "Playlist", "uri": uri, "name": name,
        "ownerV2": { "data": { "username": owner } },
        "images": { "items": [{ "sources": [{ "url": "https://mosaic.scdn.co/1", "width": null }] }] },
    } } })
}

impl Fake {
    fn answer(&self, body: &Value) -> Value {
        let variables = &body["variables"];
        let offset = variables["offset"].as_u64().unwrap_or(0) as usize;
        let page = |all: Vec<Value>| {
            let limit = variables["limit"].as_u64().unwrap() as usize;
            let items: Vec<_> = all.iter().skip(offset).take(limit).cloned().collect();
            json!({ "totalCount": all.len(), "items": items })
        };
        match body["operationName"].as_str().unwrap() {
            "profileAttributes" => {
                json!({ "me": { "profile": { "name": "Ana B", "username": "ana" } } })
            }
            "fetchLibraryTracks" => {
                let songs = (0..230).map(|n| {
                    let mut data = track(n);
                    // The address is beside the song here, not in it.
                    data.as_object_mut().unwrap().remove("uri");
                    json!({ "track": { "_uri": format!("spotify:track:{n}"), "data": data } })
                });
                json!({ "me": { "library": { "tracks": page(songs.collect()) } } })
            }
            "libraryV3" => {
                let entries = match variables["filters"][0].as_str().unwrap() {
                    "Playlists" => vec![
                        json!({ "item": { "data": { "__typename": "PseudoPlaylist", "uri": "spotify:collection:tracks" } } }),
                        json!({ "item": { "data": { "__typename": "Folder", "uri": "spotify:user:ana:folder:1" } } }),
                        playlist("spotify:playlist:mine", "Road", "ana"),
                        playlist("spotify:playlist:theirs", "Hits", "spotify"),
                    ],
                    "Albums" => vec![json!({ "item": { "data": {
                        "uri": "spotify:album:1", "name": "Tides",
                        "artists": { "items": [{ "profile": { "name": "Ana" } }] },
                    } } })],
                    _ => vec![json!({ "item": { "data": {
                        "uri": "spotify:artist:1", "profile": { "name": "Ana" },
                        "visuals": { "avatarImage": { "sources": [{ "url": "https://elsewhere.example/1" }] } },
                    } } })],
                };
                json!({ "me": { "libraryV3": page(entries) } })
            }
            "fetchPlaylist" if self.closed && variables["uri"] == "spotify:playlist:theirs" => {
                json!({ "playlistV2": { "__typename": "NotFound" } })
            }
            "fetchPlaylist" if variables["uri"] == "spotify:playlist:long" => {
                let entries = (0..250).map(|n| json!({ "itemV2": { "data": track(n) } }));
                json!({ "playlistV2": {
                    "__typename": "Playlist", "name": "Daily Mix 1",
                    "ownerV2": { "data": { "name": "Spotify" } },
                    "images": { "items": [{ "sources": [{ "url": "https://dailymix-images.scdn.co/1", "width": null }] }] },
                    "content": page(entries.collect()),
                } })
            }
            "fetchPlaylist" => {
                let entry = |data: Value| json!({ "itemV2": { "data": data } });
                let episode =
                    json!({ "__typename": "Episode", "uri": "spotify:episode:1", "name": "E" });
                let entries = vec![entry(track(500)), entry(episode), entry(track(3))];
                json!({ "playlistV2": { "content": page(entries) } })
            }
            "home" => {
                assert_eq!(variables["timeZone"], "Asia/Ho_Chi_Minh");
                let answer: Value =
                    serde_json::from_str(include_str!("../../tests/fixtures/spotify/home.json"))
                        .unwrap();
                answer["data"].clone()
            }
            other => panic!("{other}"),
        }
    }
}

#[async_trait]
impl Wire for Fake {
    async fn get(&self, url: &str, sp_dc: Option<&str>) -> Result<Reply> {
        if url.starts_with(TOKEN_URL) {
            assert_eq!(sp_dc, Some(COOKIE));
            self.minted.fetch_add(1, Ordering::SeqCst);
            if let Some(status) = self.refuses {
                return reply(status, json!({}));
            }
            if self.secret != 0 && !url.ends_with(&format!("totpVer={}", self.secret)) {
                return reply(400, json!({}));
            }
            return reply(
                200,
                json!({ "accessToken": "t", "isAnonymous": self.anonymous,
                    "accessTokenExpirationTimestampMs": now_ms() + 3_600_000 }),
            );
        }
        // The session goes nowhere else.
        assert_eq!(sp_dc, None);
        let text = |body: &str| {
            Ok(Reply {
                status: 200,
                body: body.into(),
                wait: None,
            })
        };
        match url {
            TIME_URL => reply(200, json!({ "serverTime": 1_700_000_000 })),
            SECRETS_URL => reply(
                200,
                json!([{ "v": 62, "s": "GEZDGNBV" }, { "v": 61, "s": "GEZDGNBVGY" }]),
            ),
            SITE => {
                text(r#"<script src="https://evil.example/cdn/build/web-player/web-player.1a.js">"#)
            }
            "https://open.spotifycdn.com/cdn/build/web-player/web-player.1a.js" => text(&format!(
                r#"x=new a.l("libraryV3","query","{NEW_HASH}",null),y=new a.l("home","query","{NEW_HASH}",null)"#
            )),
            _ => panic!("{url}"),
        }
    }

    async fn query(
        &self,
        token: &str,
        sp_dc: &str,
        body: &Value,
        languages: Option<&str>,
    ) -> Result<Reply> {
        assert_eq!((token, sp_dc), ("t", COOKIE));
        if take(&self.ended) {
            return reply(401, json!({}));
        }
        if take(&self.busy) {
            return reply(429, json!({}));
        }
        let hash = &body["extensions"]["persistedQuery"]["sha256Hash"];
        let retired = ["libraryV3", "home"].contains(&body["operationName"].as_str().unwrap());
        // Only what Spotify names itself is asked for in a language.
        let home = body["operationName"] == "home";
        assert_eq!(languages, home.then_some("vi-VN,vi;q=0.9,en;q=0.5"));
        if self.retired && retired && hash != NEW_HASH {
            return reply(412, json!("Invalid query hash"));
        }
        reply(200, json!({ "data": self.answer(body) }))
    }
}

fn account(wire: Fake) -> (tempfile::TempDir, Account<Fake>) {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::new(dir.path().join("s.bin"), Box::new(FakeVault(true)));
    (dir, Account::new(store, wire))
}

#[test]
fn finds_the_session_in_what_was_pasted() {
    for text in [
        COOKIE.to_string(),
        format!("  \"{COOKIE}\"; "),
        format!("sp_dc={COOKIE}"),
        format!("sp_t=1; sp_dc={COOKIE}; sp_key=2"),
        format!(".spotify.com\tTRUE\t/\tTRUE\t0\tsp_dc\t{COOKIE}\n"),
    ] {
        assert_eq!(pasted(&text).as_deref(), Some(COOKIE), "{text}");
    }
    for text in ["", "sp_dc", "sp_dc=short", &format!("{COOKIE} {COOKIE}")] {
        assert_eq!(pasted(text), None, "{text}");
    }
}

#[test]
fn takes_the_session_only_from_spotify() {
    let jar = |domain| [("sp_t", "x", ".spotify.com"), ("sp_dc", COOKIE, domain)];
    assert!(session_in(jar(".spotify.com")).is_some());
    assert!(session_in(jar("notspotify.com")).is_none());
}

#[tokio::test]
async fn keeps_a_session_that_works_sealed_until_signed_out() {
    let (dir, account) = account(Fake::default());
    account.sign_in(&format!("sp_dc={COOKIE}")).await.unwrap();
    assert_eq!(account.session().unwrap().name, "Ana B");
    assert_eq!(
        format!("{:?}", account.session()),
        "Some(Session(redacted))"
    );
    let kept = std::fs::read(dir.path().join("s.bin")).unwrap();
    assert!(!String::from_utf8_lossy(&kept).contains(COOKIE));
    account.sign_out().await.unwrap();
    assert!(account.session().is_none());
    assert_eq!(account.library().await.unwrap_err().code, Code::SignedOut);
}

#[tokio::test]
async fn tells_a_refused_session_from_trouble() {
    let refused = [
        (
            Fake {
                refuses: Some(401),
                ..Fake::default()
            },
            Code::SignedOut,
        ),
        (
            Fake {
                anonymous: true,
                ..Fake::default()
            },
            Code::SignedOut,
        ),
        (
            Fake {
                refuses: Some(503),
                ..Fake::default()
            },
            Code::Network,
        ),
        (
            Fake {
                refuses: Some(429),
                ..Fake::default()
            },
            Code::Network,
        ),
        (
            Fake {
                refuses: Some(400),
                ..Fake::default()
            },
            Code::Parse,
        ),
    ];
    for (wire, code) in refused {
        let (_dir, account) = account(wire);
        assert_eq!(account.sign_in(COOKIE).await.unwrap_err().code, code);
        assert!(account.session().is_none());
    }
}

#[tokio::test]
async fn a_session_that_ended_is_forgotten_but_not_when_offline() {
    for (status, kept) in [(401, false), (503, true)] {
        let (_dir, mut account) = account(Fake::default());
        account.sign_in(COOKIE).await.unwrap();
        account.wire.refuses = Some(status);
        *lock(&account.token) = None;
        assert!(account.library().await.is_err());
        assert_eq!(account.session().is_some(), kept);
    }
}

#[tokio::test]
async fn takes_the_newer_secret_when_the_old_one_is_turned_down() {
    let (_dir, account) = account(Fake {
        secret: 62,
        ..Fake::default()
    });
    account.sign_in(COOKIE).await.unwrap();
    assert_eq!(account.wire.minted.load(Ordering::SeqCst), 2);
    // Known from then on.
    *lock(&account.token) = None;
    account.sign_in(COOKIE).await.unwrap();
    assert_eq!(account.wire.minted.load(Ordering::SeqCst), 3);
}

#[tokio::test(start_paused = true)]
async fn reads_the_whole_library_in_spotifys_order() {
    let (_dir, account) = account(Fake {
        retired: true,
        busy: 2.into(),
        ended: 1.into(),
        ..Fake::default()
    });
    account.sign_in(COOKIE).await.unwrap();
    let library = account.library().await.unwrap();
    let lists: Vec<_> = library
        .lists
        .iter()
        .zip(&library.sources)
        .map(|(l, s)| (l.kind, l.name.as_str(), s.address.as_str(), s.follows))
        .collect();
    assert_eq!(
        lists,
        [
            (Kind::Liked, "", "liked:ana", false),
            (Kind::Playlist, "Road", "spotify:playlist:mine", false),
            (Kind::Albums, "", "albums:ana", false),
            (Kind::Artists, "", "artists:ana", false),
            (Kind::Playlist, "Hits", "spotify:playlist:theirs", true),
        ]
    );
    // 230 liked, one more in the playlists, an album and an Artist.
    assert_eq!(library.items.len(), 233);
    let fourth = &library.items[3];
    assert_eq!(fourth.artists, ["Ana", "Bo"]);
    assert_eq!((fourth.title.as_str(), fourth.duration_sec), ("Song 3", 61));
    assert_eq!(fourth.uri.as_deref(), Some("spotify:track:3"));
    assert_eq!(fourth.cover.as_deref(), Some("https://i.scdn.co/image/300"));
    assert_eq!(
        (fourth.album.as_deref(), fourth.explicit),
        (Some("Tides"), true)
    );
    let road = library.sources[1].cover.as_deref();
    assert_eq!(road, Some("https://mosaic.scdn.co/1"));
    assert_eq!(library.items[231].cover, None);
    let places: Vec<_> = fourth.places.iter().map(|p| (p.list, p.at)).collect();
    assert_eq!(places, [(0, 3), (1, 1), (4, 1)]);
    assert!(library.skipped.is_empty());
}

#[tokio::test]
async fn a_playlist_that_is_closed_does_not_stop_the_rest() {
    let (_dir, account) = account(Fake {
        closed: true,
        ..Fake::default()
    });
    account.sign_in(COOKIE).await.unwrap();
    let library = account.library().await.unwrap();
    assert_eq!(library.skipped, ["Hits"]);
    assert_eq!(library.lists.len(), 4);
}

#[tokio::test]
async fn home_has_spotifys_sections_with_what_kumo_can_open() {
    let (_dir, account) = account(Fake {
        retired: true,
        ..Fake::default()
    });
    account.sign_in(COOKIE).await.unwrap();
    let home = account
        .home(Language::Vi, "Asia/Ho_Chi_Minh")
        .await
        .unwrap();
    let ids = |shelf: &HomeShelf| -> Vec<String> {
        shelf.items.iter().map(|i| i.id().to_string()).collect()
    };
    // Without the untitled section, the one with only podcasts and the one named by a template.
    let sections: Vec<_> = home.iter().map(|s| s.id.as_deref().unwrap()).collect();
    assert_eq!(
        sections,
        [
            "spotify:section:madeforyou",
            "spotify:section:recent",
            "spotify:section:topmixes"
        ]
    );
    // The third card repeats the first.
    assert_eq!(
        ids(&home[0]),
        [
            "spotify:playlist:37i9dQZEVXcDiscoverWkly",
            "spotify:playlist:37i9dQZF1E37DailyMix01"
        ]
    );
    assert!(matches!(&home[0].items[1], CatalogItem::Playlist(p)
        if p.title == "Günlük Mix" && p.author.as_deref() == Some("Spotify")));
    // Liked songs and the episode are gone.
    assert_eq!(
        ids(&home[1]),
        [
            "spotify:album:1El3k8dU3sKyoGUeuyrolH",
            "spotify:artist:mve",
            "spotify:track:6habFhsOp2NvshLv26DqMb"
        ]
    );
    assert!(matches!(&home[1].items[2], CatalogItem::Track(t)
        if t.artists == ["Duman"] && t.duration_sec == 245));
    // An Artist whose data does not say what it is, and nothing for the closed playlist.
    assert_eq!(home[2].items.len(), 2);
}

#[tokio::test]
async fn opens_a_long_playlist_whole() {
    let (_dir, account) = account(Fake::default());
    account.sign_in(COOKIE).await.unwrap();
    let page = account.open("spotify:playlist:long").await.unwrap();
    assert_eq!(page.playlist.title, "Daily Mix 1");
    assert_eq!(page.playlist.author.as_deref(), Some("Spotify"));
    assert_eq!(page.tracks.len(), 250);
    assert_eq!(page.tracks[249].video_id, "spotify:track:249");
}

#[tokio::test]
async fn a_closed_playlist_and_a_session_that_ended_are_told_apart() {
    let (_dir, mut account) = account(Fake {
        closed: true,
        ..Fake::default()
    });
    account.sign_in(COOKIE).await.unwrap();
    let closed = account.open("spotify:playlist:theirs").await.unwrap_err();
    assert_eq!(closed.code, Code::NotFound);
    assert!(account.session().is_some());
    account.wire.refuses = Some(401);
    *lock(&account.token) = None;
    let ended = account.open("spotify:playlist:long").await.unwrap_err();
    assert_eq!(ended.code, Code::SignedOut);
    assert!(account.session().is_none());
}
