//! Real YouTube requests, run by hand: `cargo test --test live -- --ignored --nocapture`.

use kumo_lib::browse::Page;
use kumo_lib::catalog::{CatalogService, CatalogSource, Filter, YtMusicSource};
use kumo_lib::lyrics::{parse_lrc, pick, Lrclib, LyricsSource, Query};
use kumo_lib::model::CatalogItem;
use kumo_lib::settings::Language;
use kumo_lib::stream::{InnertubeResolver, StreamResolver};

#[tokio::test]
#[ignore = "needs network access to YouTube"]
async fn catalog_pages_and_stream() {
    let catalog = CatalogService::new(YtMusicSource::new().unwrap());

    let home = catalog.home(Language::En, "").await.expect("home");
    for shelf in &home {
        println!("home shelf {:?}: {} items", shelf.title, shelf.items.len());
    }
    assert!(!home.is_empty());

    let all = catalog.search("daft punk", None).await.expect("search");
    println!(
        "search: top={} songs={} albums={} artists={} playlists={}",
        all.top.is_some(),
        all.songs.len(),
        all.albums.len(),
        all.artists.len(),
        all.playlists.len()
    );
    assert!(all.top.is_some(), "top result");
    assert!(!all.songs.is_empty(), "songs under all");
    println!("sample {}", serde_json::to_string(&all.songs[0]).unwrap());
    println!("sample {}", serde_json::to_string(&all.albums[0]).unwrap());
    println!(
        "sample {}",
        serde_json::to_string(&all.playlists[0]).unwrap()
    );
    println!(
        "sample {}",
        serde_json::to_string(&home[0].items[0]).unwrap()
    );

    for filter in [
        Filter::Songs,
        Filter::Albums,
        Filter::Artists,
        Filter::Playlists,
    ] {
        let results = catalog
            .search("daft punk", Some(filter))
            .await
            .expect("filter");
        println!(
            "search {filter:?}: songs={} albums={} artists={} playlists={}",
            results.songs.len(),
            results.albums.len(),
            results.artists.len(),
            results.playlists.len()
        );
    }

    let artists = catalog
        .search("daft punk", Some(Filter::Artists))
        .await
        .unwrap()
        .artists;
    let artist = catalog
        .artist(&artists[0].channel_id)
        .await
        .expect("artist");
    println!(
        "artist {}: top={} albums={} singles={}",
        artist.artist.name,
        artist.top_songs.len(),
        artist.albums.len(),
        artist.singles.len()
    );

    let album = catalog
        .album(&artist.albums[0].browse_id)
        .await
        .expect("album");
    println!("album {}: {} tracks", album.album.title, album.tracks.len());

    println!(
        "sample {}",
        serde_json::to_string(&artist.singles[0]).unwrap()
    );
    println!(
        "sample {}",
        serde_json::to_string(&album.tracks[0]).unwrap()
    );

    let playlist_id = home
        .iter()
        .flat_map(|s| &s.items)
        .find_map(|i| match i {
            CatalogItem::Playlist(p) => Some(p.playlist_id.clone()),
            _ => None,
        })
        .or_else(|| all.playlists.first().map(|p| p.playlist_id.clone()))
        .expect("a playlist to open");
    let playlist = catalog.playlist(&playlist_id).await.expect("playlist");
    println!(
        "playlist {}: {} tracks",
        playlist.playlist.title,
        playlist.tracks.len()
    );

    let stream = <InnertubeResolver>::default()
        .resolve(&album.tracks[0].video_id)
        .await
        .expect("stream");
    let response = reqwest::Client::new()
        .get(&stream.url)
        .header("Range", "bytes=0-2047")
        .send()
        .await
        .expect("range request");
    println!("stream {} -> {}", stream.mime_type, response.status());
    assert_eq!(response.status(), 206);
}

#[tokio::test]
#[ignore = "needs network access to YouTube"]
async fn discography_and_a_single_video() {
    let catalog = CatalogService::new(YtMusicSource::new().unwrap());
    let artists = catalog
        .search("daft punk", Some(Filter::Artists))
        .await
        .expect("artists");
    let page = catalog
        .artist(&artists.artists[0].channel_id)
        .await
        .expect("artist");
    println!(
        "albums={} singles={} more_albums={} more_singles={}",
        page.albums.len(),
        page.singles.len(),
        page.more_albums.is_some(),
        page.more_singles.is_some()
    );
    for more in [&page.more_albums, &page.more_singles]
        .into_iter()
        .flatten()
    {
        let all = catalog
            .releases(&more.browse_id, &more.params)
            .await
            .expect("releases");
        println!("all releases: {}", all.len());
        assert!(!all.is_empty());
    }
    let track = catalog
        .track(&page.top_songs[0].video_id)
        .await
        .expect("track");
    println!("track {}", serde_json::to_string(&track).unwrap());
}

#[tokio::test]
#[ignore = "needs network access to LRCLIB"]
async fn lyrics_from_lrclib() {
    let source = Lrclib(reqwest::Client::new());
    let found = source
        .search(Query {
            video_id: "",
            title: "Instant Crush",
            artist: "Daft Punk",
            seconds: 337,
        })
        .await
        .expect("search");
    println!("{} records", found.len());
    let best = pick(&found, 338).expect("a match");
    let lines = parse_lrc(best.synced_lyrics.as_deref().expect("synced"));
    println!("id={} lines={}", best.id, lines.len());
    assert!(!lines.is_empty());
    assert_eq!(source.get("", best.id).await.expect("get").id, best.id);
}

#[tokio::test]
#[ignore = "needs network access to YouTube"]
async fn credits_of_a_label_upload() {
    let catalog = CatalogService::new(YtMusicSource::new().unwrap());
    let found = catalog
        .search("daft punk get lucky", Some(Filter::Songs))
        .await
        .expect("search");
    let credits = kumo_lib::credits::fetch(&found.songs[0].video_id)
        .await
        .expect("credits");
    println!("{credits:?}");
    assert!(credits.is_some());
}

#[tokio::test]
#[ignore = "needs network access to MusicBrainz"]
async fn upcoming_releases_answer() {
    let client = reqwest::Client::new();
    let found = kumo_lib::upcoming::fetch(&client, "Taylor Swift")
        .await
        .expect("musicbrainz");
    println!("{found:?}");
}

#[tokio::test]
#[ignore = "needs network access to YouTube"]
async fn radios_of_every_kind_and_the_categories() {
    use kumo_lib::radio::source::{Seed, Suggestions};
    let source = YtMusicSource::new().unwrap();
    let categories = source.categories().await.expect("categories");
    assert!(categories.len() > 20, "{}", categories.len());
    let genre = categories.last().unwrap();
    let artist = "UCwZEU0wAwIyZb4x5G_KJp2w";
    for seed in [
        Seed::Track {
            video_id: "dQw4w9WgXcQ".into(),
        },
        Seed::Artist {
            channel_id: artist.into(),
        },
        Seed::Album {
            browse_id: "MPREb_vkyinRoIcje".into(),
        },
        Seed::Category {
            params: genre.params.clone(),
        },
    ] {
        let tracks = source.similar(&seed).await.expect("radio");
        println!(
            "{seed:?}: {} tracks, first {:?}",
            tracks.len(),
            tracks.first().map(|t| &t.title)
        );
        assert!(tracks.len() > 10, "{seed:?}");
    }
}

#[tokio::test]
#[ignore = "needs network access to YouTube"]
async fn a_line_of_the_lyrics_finds_the_song() {
    let catalog = CatalogService::new(YtMusicSource::new().unwrap());
    for (line, title) in [
        (
            "is this the real life is this just fantasy",
            "Bohemian Rhapsody",
        ),
        (
            "em là ai từ đâu bước đến nơi đây dịu dàng chân phương",
            "Nơi Này Có Anh",
        ),
    ] {
        let found = catalog
            .search(line, Some(Filter::Songs))
            .await
            .expect("search");
        assert!(
            found
                .songs
                .iter()
                .take(5)
                .any(|s| format!("{s:?}").contains(title)),
            "{line}"
        );
    }
}

/// The spike for ADR 0021: what pictures there are, and that each has an address.
#[tokio::test]
#[ignore = "needs network access to YouTube"]
async fn video_streams_without_sound() {
    use innertube_rs::Innertube;
    for id in ["fJ9rUzIMcZQ", "FN7ALfpGxiI"] {
        let client = Innertube::new().await.unwrap();
        let info = client.get_basic_info(id, None).await.unwrap();
        let data = info.player_response.streaming_data.expect("streams");
        for f in &data.adaptive_formats {
            if f.mime_type.starts_with("video/") {
                println!(
                    "{id} itag {} {} {:?}p {:?} fps {} b/s url={}",
                    f.itag,
                    f.mime_type,
                    f.height,
                    f.fps,
                    f.bitrate,
                    f.url.is_some()
                );
            }
        }
    }
}

/// `KUMO_SONG` is a file of raw mono 32-bit floats at 16 kHz:
/// `ffmpeg -i song.m4a -t 10 -ac 1 -ar 16000 -f f32le song.raw`. `KUMO_RATE` for another rate.
#[tokio::test]
#[ignore = "needs network access to Shazam and a recording"]
async fn shazam_names_a_recording() {
    use kumo_lib::recognize::{print_of, Recognizer, Shazam};
    let path = std::env::var("KUMO_SONG").expect("KUMO_SONG");
    let samples: Vec<f32> = std::fs::read(path)
        .unwrap()
        .chunks_exact(4)
        .map(|b| f32::from_le_bytes(b.try_into().unwrap()))
        .collect();
    let rate = std::env::var("KUMO_RATE").map_or(16_000, |r| r.parse().unwrap());
    let print = print_of(&samples, rate).unwrap();
    let song = Shazam(reqwest::Client::new()).ask(&print).await.unwrap();
    println!("{song:?}");
    assert!(song.is_some());
}

#[tokio::test]
#[ignore = "needs network access to NetEase"]
async fn words_from_netease() {
    use kumo_lib::netease::NetEase;
    let source = NetEase(reqwest::Client::new());
    let found = source
        .search(Query {
            video_id: "",
            title: "Hello",
            artist: "Adele",
            seconds: 295,
        })
        .await
        .unwrap();
    let worded = found.iter().find(|r| r.has_word_sync).expect("words");
    let lines = parse_lrc(worded.synced_lyrics.as_deref().unwrap());
    println!("{} records; {:?}", found.len(), lines[3]);
    assert!(lines.iter().any(|l| l.words.len() > 3));
    assert!(source.get("", worded.id).await.unwrap().has_word_sync);
}

#[tokio::test]
#[ignore = "needs network access to the Apple directory and LibriVox"]
async fn shows_from_apple_and_librivox() {
    use kumo_lib::spoken::{books, directory, web};
    let client = web::client().unwrap();
    let page = web::text(&client, &directory::address("history"))
        .await
        .unwrap();
    let podcasts = directory::parse(&page);
    println!("{:?}", podcasts.first());
    assert!(podcasts.len() > 5);
    let found = books::search(&client, "", 0, 2, 1).await.unwrap();
    println!("{:?}", found.first());
    let source = &found.first().expect("a French book").source;
    let page = web::text(&client, source).await.unwrap();
    let number = books::number(&page).expect("a number");
    let book = web::text(&client, &books::book_address(number))
        .await
        .unwrap();
    assert!(books::parse_book(&book).is_ok());
}

#[tokio::test]
#[ignore = "needs network access to radio-browser.info"]
async fn stations_from_the_directory() {
    use kumo_lib::{spoken::web, stations};
    let client = web::client().unwrap();
    let found = stations::search(&client, "jazz", "", "", stations::Order::Clicks, 0)
        .await
        .unwrap();
    println!("{} {:?}", found.len(), found.first());
    assert!(found.len() > 10);
    let again = stations::look_up(&client, &found[0].id).await.unwrap();
    assert_eq!(again.name, found[0].name);
    let countries = stations::countries(&client).await.unwrap();
    assert!(countries.iter().any(|c| c.code == "VN"));
    // Stations are on hosts of their own, so this only says what came of it.
    for station in found.iter().take(5) {
        let on_air = stations::on_air(&client, &station.url).await;
        println!("{}: {on_air:?}", station.name);
    }
}

#[tokio::test]
#[ignore = "needs network access to YouTube Music"]
async fn the_official_video_of_a_song() {
    use kumo_lib::videos;
    let catalog = CatalogService::new(YtMusicSource::new().unwrap());
    for query in [
        "Adele Hello",
        "Sơn Tùng M-TP Nơi Này Có Anh",
        "Coldplay Yellow",
        "Đen Vâu Nấu Ăn Cho Em",
    ] {
        let songs = catalog.search(query, Some(Filter::Songs)).await.unwrap();
        let song = &songs.songs[0];
        let moves = videos::has_picture(&catalog, &song.video_id).await.unwrap();
        let found = videos::find(&catalog, song).await.unwrap();
        println!(
            "{} ({:?}, moves: {moves}) -> {:?}",
            song.title,
            song.artists,
            found.sure.map(|t| (t.video_id, t.title))
        );
        for other in found.others {
            println!("    {} | {:?}", other.title, other.artists);
        }
    }
}

#[tokio::test]
#[ignore = "needs network access to YouTube"]
async fn a_spotify_library_is_matched() {
    let catalog = CatalogService::new(YtMusicSource::new().unwrap());
    let zip = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/spotify/my_spotify_data.zip"
    );
    let (lists, items) = kumo_lib::spotify::read(&[zip.into()]).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let library = kumo_lib::library::LibraryRepo::open(&dir.path().join("a.db")).unwrap();
    let job = library.start_lists("Spotify", lists, items).unwrap();
    let mut missing = 0;
    while let Some(step) = kumo_lib::import::step(&library, &catalog, &job.id)
        .await
        .unwrap()
    {
        let first = step.item.candidates.first();
        println!(
            "{} {:?}: {:?} {:?}",
            step.item.title,
            step.item.artists,
            step.item.status,
            first.map(|t| (&t.title, &t.artists, &t.video_id))
        );
        missing += usize::from(step.item.status == kumo_lib::import::Status::Missing);
    }
    println!("{:?}", library.save_lists(&job.id).unwrap());
    // The file of the listener's own in it is made up.
    assert!(missing <= 1);
}

#[tokio::test]
#[ignore = "needs network access to YouTube"]
async fn captions_of_a_podcast() {
    use kumo_lib::spoken::captions::{find, Wanted};
    // Its feed has no transcript; the length is that in the feed.
    let wanted = Wanted {
        title: "753 クリスマスについて話そう！",
        show: "The Bite size Japanese Podcast",
        duration_sec: 1553.0,
    };
    let found = find(&wanted).await.unwrap().expect("captions");
    println!("{}: {} lines", found.video_id, found.lines.len());
    assert!(found.lines.len() > 100);
    assert!(found
        .lines
        .windows(2)
        .all(|w| w[0].start_sec <= w[1].start_sec));
}

/// The check behind ADR-0031: `KUMO_VIDEOS` names videos, `id,id,...`. For each it finds the
/// lyrics and the song, compares the sound, and says how far each stretch was moved.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs network access to YouTube and LRCLIB"]
async fn lyrics_are_fitted_to_music_videos() {
    use kumo_lib::engine::http::Http;
    use kumo_lib::engine::media::{Cancel, Limits, Media};
    use kumo_lib::fit_commands::{prints, song_of};
    use kumo_lib::library::LibraryRepo;
    use std::sync::Arc;

    let videos = std::env::var("KUMO_VIDEOS").unwrap_or_else(|_| "FNbT75NoaAI".into());
    let catalog = CatalogService::new(YtMusicSource::new().unwrap());
    let dir = tempfile::tempdir().unwrap();
    let library = LibraryRepo::open(&dir.path().join("kumo.db")).unwrap();
    let sources: Vec<Box<dyn LyricsSource>> = vec![Box::new(Lrclib(reqwest::Client::new()))];
    let own_title = kumo_lib::titles::OnYouTube(reqwest::Client::new());
    let resolver = <InnertubeResolver>::default();
    let runtime = tokio::runtime::Handle::current();
    for id in videos.split(',').map(str::trim) {
        let mut track = catalog.track(id).await.expect("the video");
        println!("\n{id} {} · {} s", track.title, track.duration_sec);
        let shown = kumo_lib::lyrics::load(&sources, &own_title, &library, &track)
            .await
            .unwrap();
        let Some(take) = kumo_lib::lyrics::unfitted(&library, id).unwrap() else {
            println!("  nothing to fit: {:?}", shown.status);
            continue;
        };
        if let Some(title) = &take.title {
            println!("  is called {title}");
            track.title = title.clone();
        }
        let Some(song) = song_of(&catalog, &track, take.seconds).await.unwrap() else {
            println!("  no song of {} s in the Catalog", take.seconds);
            continue;
        };
        println!("  song {} · {} s", song.video_id, song.duration_sec);
        let mut both = Vec::new();
        for id in [&song.video_id, &track.video_id] {
            let url = resolver.resolve(id).await.expect("stream").url;
            let http = Http::new(Http::client().unwrap(), runtime.clone(), |url| {
                Box::pin(async move { Ok(url) })
            });
            let done = tokio::task::spawn_blocking(move || {
                let media = Media::open(Arc::new(http), url, Limits::default());
                prints(&media, &Cancel::default())
            });
            both.push(done.await.unwrap().expect("audio"));
        }
        let lines = parse_lrc(take.synced.as_deref().unwrap());
        let started = std::time::Instant::now();
        let fitted = kumo_lib::fit::fit(&lines, &both[0], &both[1]);
        println!("  compared in {:?}", started.elapsed());
        let Some(fitted) = fitted else {
            println!("  not sure");
            continue;
        };
        println!("  {} of {} lines", fitted.len(), lines.len());
        let mut last = None;
        // Lines keep their order, and only a scene cut out drops some.
        let mut left = lines.iter();
        for line in &fitted {
            let Some(from) = left.find(|l| l.text == line.text) else {
                break;
            };
            let later = line.time_ms - from.time_ms;
            if last != Some(later) {
                println!(
                    "  from {:.1} s of the song: {later} ms later",
                    from.time_ms as f64 / 1000.0
                );
                last = Some(later);
            }
        }
    }
}

/// Each part of Home by itself, in both languages, then the pages that open from it.
#[tokio::test]
#[ignore = "needs network access to YouTube"]
async fn home_in_each_language() {
    let source = YtMusicSource::new().unwrap();
    for language in [Language::Vi, Language::En] {
        for page in Page::ALL {
            let shelves = source.shelves(page, language, "").await.expect("page");
            println!("{page:?} {}: {} shelves", language.code(), shelves.len());
        }
    }
    let catalog = CatalogService::new(source);
    for language in [Language::Vi, Language::En] {
        let home = catalog.home(language, "").await.expect("home");
        println!("Home {}: {} shelves", language.code(), home.len());
        for shelf in &home {
            let first = serde_json::to_string(&shelf.items[0]).unwrap();
            println!(
                "  {:?}: {} items, {first:.260}",
                shelf.title,
                shelf.items.len()
            );
        }
        assert!(home.len() > 8);
    }
    let similar = catalog
        .similar("UCRr1xG_2WIDs18a6cIiCxeA")
        .await
        .expect("similar");
    println!("similar: {}", similar.len());
    for id in ["UCAiwgUGb0MVz0NZeKcNvyVw", "UC-l1GAYzCSb8TtWqGxU2K5Q"] {
        let page = catalog.artist(id).await.expect("channel");
        println!(
            "{:?}: {} videos, {} playlists",
            page.artist,
            page.videos.len(),
            page.playlists.len()
        );
        assert!(!page.videos.is_empty() || !page.playlists.is_empty());
    }
    let gone = catalog
        .artist("UCAAAAAAAAAAAAAAAAAAAAAA")
        .await
        .unwrap_err();
    assert_eq!(gone.code, kumo_lib::error::Code::NotFound);
}

/// The lists that podcasts, Stations and audiobooks start with.
#[tokio::test]
#[ignore = "needs network access to Apple and radio-browser.info"]
async fn popular_podcasts_and_stations() {
    use kumo_lib::spoken::{directory, web};
    use kumo_lib::stations::{self, Order};

    let client = web::client().unwrap();
    for country in ["VN", "US"] {
        let chart = web::text(&client, &directory::chart_address(country))
            .await
            .unwrap();
        let numbers = directory::parse_chart(&chart).unwrap();
        let answer = web::text(&client, &directory::lookup_address(&numbers))
            .await
            .unwrap();
        let found = directory::in_order(&numbers, &answer);
        println!(
            "{country}: {} in the chart, {} with a feed: {:?}",
            numbers.len(),
            found.len(),
            found[0]
        );
        assert!(found.len() > 15);
        for order in [Order::Clicks, Order::Votes] {
            let found = stations::search(&client, "", "", country, order, 0)
                .await
                .unwrap();
            println!(
                "  {order:?}: {} stations, first {:?}",
                found.len(),
                found[0].name
            );
            assert!(found.len() > 10);
        }
    }
    let none = web::text(&client, &directory::chart_address("KP"))
        .await
        .unwrap_err();
    assert_eq!(none.code, kumo_lib::error::Code::NotFound);
}

#[tokio::test]
#[ignore = "needs network access to archive.org"]
async fn popular_and_new_audiobooks() {
    use kumo_lib::spoken::{archive, books, web};

    let client = web::client().unwrap();
    for order in [archive::Order::Popular, archive::Order::Recent] {
        for language in [1, 3, 98] {
            let address = archive::address(order, language, 1).unwrap();
            let found = archive::parse(&web::text(&client, &address).await.unwrap()).unwrap();
            println!(
                "{order:?} {language}: {} books, {:?}",
                found.len(),
                found.first()
            );
        }
    }
    let address = archive::address(archive::Order::Popular, 1, 1).unwrap();
    let found = archive::parse(&web::text(&client, &address).await.unwrap()).unwrap();
    let book = web::text(&client, &found[0].source).await.unwrap();
    println!("{:?}", books::page_of(&book));
    assert!(!books::parse_book(&book).unwrap().episodes.is_empty());
}

/// Each country has its own Charts wherever this runs, and one without any has none.
#[tokio::test]
#[ignore = "needs network access to YouTube"]
async fn charts_of_a_country() {
    let catalog = CatalogService::new(YtMusicSource::new().unwrap());
    for country in ["VN", "US", "GB"] {
        let items = catalog
            .country(country, Language::Vi)
            .await
            .expect("charts");
        println!("{country}: {}", serde_json::to_string(&items).unwrap());
        assert!(items.len() > 10);
    }
    let none = catalog.country("LA", Language::Vi).await.expect("charts");
    assert!(none.is_empty());
}
