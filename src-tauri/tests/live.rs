//! Real YouTube requests, run by hand: `cargo test --test live -- --ignored --nocapture`.

use kumo_lib::catalog::{CatalogService, Filter, YtMusicSource};
use kumo_lib::model::CatalogItem;
use kumo_lib::stream::{InnertubeResolver, StreamResolver};

#[tokio::test]
#[ignore = "needs network access to YouTube"]
async fn catalog_pages_and_stream() {
    let catalog = CatalogService::new(YtMusicSource::new().unwrap());

    let home = catalog.home().await.expect("home");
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
