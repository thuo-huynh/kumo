//! Anonymous YouTube Music Catalog. `CatalogSource` returns ytmusicapi-shaped
//! JSON; `CatalogService` turns it into the domain model and drops broken items.

use async_trait::async_trait;
use serde_json::Value;
use ytmusicapi::parsers::browsing::parse_mixed_content;
use ytmusicapi::{Error as YtError, SearchFilter, YTMusic};

use crate::error::{AppError, Code, Result};
use crate::model::*;

#[async_trait]
pub trait CatalogSource: Send + Sync {
    async fn home(&self) -> Result<Vec<Value>>;
    async fn search(&self, query: &str, filter: Option<Filter>) -> Result<Vec<Value>>;
    /// The artist header and top songs (`get_artist`).
    async fn artist(&self, channel_id: &str) -> Result<Value>;
    /// The artist's channel carousels: `albums` and `singles` (`get_channel`).
    async fn artist_releases(&self, channel_id: &str) -> Result<Value>;
    /// Every release behind a section's "more" link.
    async fn all_releases(&self, browse_id: &str, params: &str) -> Result<Vec<Value>>;
    async fn song(&self, video_id: &str) -> Result<Value>;
    async fn album(&self, browse_id: &str) -> Result<Value>;
    async fn playlist(&self, playlist_id: &str) -> Result<Value>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Filter {
    Songs,
    Albums,
    Artists,
    Playlists,
    /// Any video of a song, uploads by listeners too.
    Videos,
}

pub struct YtMusicSource {
    client: YTMusic,
}

impl YtMusicSource {
    pub fn new() -> Result<Self> {
        Ok(Self {
            client: YTMusic::new().map_err(|e| map_error(e, false))?,
        })
    }
}

/// `lookup` is true when the request names one page by id, so a response the
/// parser cannot walk means the page does not exist.
fn map_error(error: YtError, lookup: bool) -> AppError {
    let message = error.to_string();
    let code = match &error {
        YtError::Http(_) => Code::Network,
        YtError::ServerError(m) if lookup && (m.contains("HTTP 404") || m.contains("HTTP 400")) => {
            Code::NotFound
        }
        YtError::ServerError(_) | YtError::GatedError(_) => Code::Network,
        YtError::Navigation(_) if lookup => Code::NotFound,
        YtError::UserError(_) if lookup => Code::NotFound,
        YtError::Navigation(_) | YtError::Json(_) => Code::Parse,
        _ => Code::Internal,
    };
    AppError::new(code, message)
}

#[async_trait]
impl CatalogSource for YtMusicSource {
    /// Not `get_home`: ytmusic-rs 0.1.1 looks for `pageType` in the wrong place,
    /// so its playlist and album cards come back without an id.
    async fn home(&self) -> Result<Vec<Value>> {
        let mut shelves = Vec::new();
        let mut body = [("browseId".to_string(), Value::from("FEmusic_home"))];
        loop {
            let mut raw = self
                .client
                .debug_send_request("browse", body.into_iter().collect())
                .await
                .map_err(|e| map_error(e, false))?;
            lift_page_types(&mut raw);
            let (mut parsed, next) = home_page(&raw)?;
            let done = parsed.is_empty();
            shelves.append(&mut parsed);
            match next {
                Some(token) if !done && shelves.len() < HOME_SHELVES => {
                    body = [("continuation".to_string(), Value::from(token))];
                }
                _ => return Ok(shelves),
            }
        }
    }

    async fn search(&self, query: &str, filter: Option<Filter>) -> Result<Vec<Value>> {
        if let Some(filter) = filter {
            return self.query(query, Some(filter)).await;
        }
        // The unfiltered response no longer labels songs, and the crate cannot
        // read its top card, so "all" is put together from three requests.
        let body = [("query".to_string(), Value::from(query))]
            .into_iter()
            .collect();
        let (raw, songs, mixed) = tokio::join!(
            self.client.debug_send_request("search", body),
            self.query(query, Some(Filter::Songs)),
            self.query(query, None),
        );
        let raw = raw.map_err(|e| map_error(e, false))?;
        let mut results: Vec<Value> = top_card(&raw).into_iter().collect();
        results.extend(songs?);
        results.extend(mixed?.into_iter().filter(|r| {
            r.get("category").and_then(Value::as_str) != Some("Top result")
                && r.get("resultType").and_then(Value::as_str) != Some("song")
        }));
        Ok(results)
    }

    async fn artist(&self, channel_id: &str) -> Result<Value> {
        self.client
            .get_artist(channel_id)
            .await
            .map(Value::Object)
            .map_err(|e| map_error(e, true))
    }

    async fn artist_releases(&self, channel_id: &str) -> Result<Value> {
        self.client
            .get_channel(channel_id)
            .await
            .map(Value::Object)
            .map_err(|e| map_error(e, true))
    }

    /// Not `get_artist_albums`: ytmusic-rs 0.1.1 returns an empty list for it.
    async fn all_releases(&self, browse_id: &str, params: &str) -> Result<Vec<Value>> {
        let body = [("browseId", browse_id), ("params", params)]
            .into_iter()
            .map(|(k, v)| (k.to_string(), Value::from(v)))
            .collect();
        let raw = self
            .client
            .debug_send_request("browse", body)
            .await
            .map_err(|e| map_error(e, true))?;
        Ok(release_cards(&raw))
    }

    async fn song(&self, video_id: &str) -> Result<Value> {
        self.client
            .get_song(video_id, None)
            .await
            .map_err(|e| map_error(e, true))
    }

    async fn album(&self, browse_id: &str) -> Result<Value> {
        self.client
            .get_album(browse_id)
            .await
            .map(Value::Object)
            .map_err(|e| map_error(e, true))
    }

    async fn playlist(&self, playlist_id: &str) -> Result<Value> {
        self.client
            .get_playlist(playlist_id, Some(1000), false, 0)
            .await
            .map(Value::Object)
            .map_err(|e| map_error(e, true))
    }
}

const HOME_SHELVES: usize = 6;

/// Copies each `pageType` to where the crate's parser reads it.
fn lift_page_types(value: &mut Value) {
    match value {
        Value::Object(map) => {
            if let Some(endpoint) = map.get_mut("browseEndpoint") {
                let page_type = endpoint
                    .pointer("/browseEndpointContextSupportedConfigs/browseEndpointContextMusicConfig/pageType")
                    .cloned();
                if let (Some(page_type), Some(endpoint)) = (page_type, endpoint.as_object_mut()) {
                    endpoint.insert("pageType".into(), page_type);
                }
            }
            map.values_mut().for_each(lift_page_types);
        }
        Value::Array(items) => items.iter_mut().for_each(lift_page_types),
        _ => {}
    }
}

/// The shelves of one raw Home response and the token of the next one.
fn home_page(raw: &Value) -> Result<(Vec<Value>, Option<String>)> {
    let list = raw
        .pointer("/contents/singleColumnBrowseResultsRenderer/tabs/0/tabRenderer/content/sectionListRenderer")
        .or_else(|| raw.pointer("/continuationContents/sectionListContinuation"))
        .ok_or_else(|| AppError::new(Code::Parse, "Unexpected Home response"))?;
    let shelves = list
        .get("contents")
        .and_then(Value::as_array)
        .map(parse_mixed_content)
        .unwrap_or_default();
    let next = list
        .pointer("/continuations/0/nextContinuationData/continuation")
        .and_then(Value::as_str)
        .map(String::from);
    Ok((shelves, next))
}

/// The "Top result" card of a raw search response, in the crate's item shape.
fn top_card(raw: &Value) -> Option<Value> {
    let card = raw
        .pointer(
            "/contents/tabbedSearchResultsRenderer/tabs/0/tabRenderer/content/sectionListRenderer/contents",
        )?
        .as_array()?
        .iter()
        .find_map(|section| section.get("musicCardShelfRenderer"))?;
    let title = card.pointer("/title/runs/0/text")?.as_str()?;
    let target = card.pointer("/title/runs/0/navigationEndpoint")?;
    let runs: Vec<&Value> = card
        .pointer("/subtitle/runs")
        .and_then(Value::as_array)
        .map(|runs| runs.iter().collect())
        .unwrap_or_default();
    let artists: Vec<Value> = runs
        .iter()
        .filter_map(|run| {
            let id = run
                .pointer("/navigationEndpoint/browseEndpoint/browseId")?
                .as_str()?;
            id.starts_with("UC")
                .then(|| serde_json::json!({ "name": run.get("text"), "id": id }))
        })
        .collect();
    let mut item = serde_json::json!({
        "category": "Top result",
        "title": title,
        "artists": artists,
        "thumbnails": card.pointer("/thumbnail/musicThumbnailRenderer/thumbnail/thumbnails"),
    });
    if let Some(video) = target.pointer("/watchEndpoint/videoId") {
        item["resultType"] = "song".into();
        item["videoId"] = video.clone();
        item["duration"] = runs
            .iter()
            .rev()
            .filter_map(|run| run.get("text"))
            .find(|t| t.as_str().is_some_and(|t| t.contains(':')))
            .cloned()
            .unwrap_or(Value::Null);
        return Some(item);
    }
    let browse = target.get("browseEndpoint")?;
    let page = browse
        .pointer(
            "/browseEndpointContextSupportedConfigs/browseEndpointContextMusicConfig/pageType",
        )?
        .as_str()?;
    item["browseId"] = browse.get("browseId")?.clone();
    match page {
        "MUSIC_PAGE_TYPE_ARTIST" => {
            item["resultType"] = "artist".into();
            item["artist"] = title.into();
        }
        "MUSIC_PAGE_TYPE_ALBUM" => {
            item["resultType"] = "album".into();
            item["type"] = runs.first()?.get("text")?.clone();
            item["year"] = runs.last()?.get("text")?.clone();
        }
        "MUSIC_PAGE_TYPE_PLAYLIST" => item["resultType"] = "playlist".into(),
        _ => return None,
    }
    Some(item)
}

impl YtMusicSource {
    /// One InnerTube request, for what the crate does not read.
    pub(crate) async fn raw(&self, endpoint: &str, body: Value) -> Result<Value> {
        let body = serde_json::from_value(body)
            .map_err(|e| AppError::new(Code::Internal, e.to_string()))?;
        self.client
            .debug_send_request(endpoint, body)
            .await
            .map_err(|e| map_error(e, false))
    }

    async fn query(&self, query: &str, filter: Option<Filter>) -> Result<Vec<Value>> {
        let filter = filter.map(|f| match f {
            Filter::Songs => SearchFilter::Songs,
            Filter::Albums => SearchFilter::Albums,
            Filter::Artists => SearchFilter::Artists,
            Filter::Playlists => SearchFilter::Playlists,
            Filter::Videos => SearchFilter::Videos,
        });
        self.client
            .search(query, filter, None, 20, false)
            .await
            .map_err(|e| map_error(e, false))
    }
}

fn text(value: &Value, key: &str) -> Option<String> {
    value
        .get(key)?
        .as_str()
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

fn list<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    value
        .get(key)
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default()
}

/// The largest thumbnail; the frontend rewrites its size per placement.
fn thumbnail(value: &Value) -> Option<String> {
    list(value, "thumbnails")
        .last()
        .and_then(|t| text(t, "url"))
}

fn names(value: &Value, key: &str) -> Vec<String> {
    list(value, key)
        .iter()
        .filter_map(|a| text(a, "name"))
        .collect()
}

fn duration(value: &Value) -> u32 {
    if let Some(seconds) = value.get("duration_seconds").and_then(Value::as_u64) {
        return seconds as u32;
    }
    let Some(clock) = value.get("duration").and_then(Value::as_str) else {
        return 0;
    };
    clock
        .split(':')
        .try_fold(0u32, |total, part| {
            part.parse::<u32>().ok().map(|n| total * 60 + n)
        })
        .unwrap_or(0)
}

fn album_ref(value: &Value) -> Option<AlbumRef> {
    match value.get("album")? {
        Value::String(title) if !title.is_empty() => Some(AlbumRef {
            browse_id: None,
            title: title.clone(),
        }),
        album @ Value::Object(_) => Some(AlbumRef {
            browse_id: text(album, "id"),
            title: text(album, "name")?,
        }),
        _ => None,
    }
}

fn track(value: &Value) -> Option<Track> {
    if value.get("isAvailable") == Some(&Value::Bool(false)) {
        return None;
    }
    Some(Track {
        video_id: text(value, "videoId")?,
        title: text(value, "title")?,
        artists: names(value, "artists"),
        artist_id: list(value, "artists").iter().find_map(|a| text(a, "id")),
        album: album_ref(value),
        duration_sec: duration(value),
        thumbnail_url: thumbnail(value),
        explicit: value.get("isExplicit") == Some(&Value::Bool(true)),
    })
}

/// Every album card in a raw browse response, in the crate's item shape.
fn release_cards(raw: &Value) -> Vec<Value> {
    fn walk(value: &Value, found: &mut Vec<Value>) {
        if let Some(card) = value.get("musicTwoRowItemRenderer") {
            let at = |pointer: &str| card.pointer(pointer).cloned().unwrap_or(Value::Null);
            let subtitle: Vec<&str> = card
                .pointer("/subtitle/runs")
                .and_then(Value::as_array)
                .map(|runs| {
                    runs.iter()
                        .filter_map(|r| r.get("text")?.as_str())
                        .collect()
                })
                .unwrap_or_default();
            let year = subtitle
                .last()
                .filter(|t| t.len() == 4 && t.bytes().all(|b| b.is_ascii_digit()));
            found.push(serde_json::json!({
                "title": at("/title/runs/0/text"),
                "browseId": at("/navigationEndpoint/browseEndpoint/browseId"),
                "type": subtitle.first().filter(|_| subtitle.len() > 1),
                "year": year,
                "thumbnails": at("/thumbnailRenderer/musicThumbnailRenderer/thumbnail/thumbnails"),
            }));
            return;
        }
        match value {
            Value::Object(map) => map.values().for_each(|v| walk(v, found)),
            Value::Array(list) => list.iter().for_each(|v| walk(v, found)),
            _ => {}
        }
    }
    let mut found = Vec::new();
    walk(raw, &mut found);
    found
}

fn release_kind(label: Option<String>) -> String {
    match label.map(|l| l.to_lowercase()).as_deref() {
        Some("single") => "single",
        Some("ep") => "ep",
        _ => "album",
    }
    .to_string()
}

fn album_summary(value: &Value) -> Option<AlbumSummary> {
    let browse_id = text(value, "browseId").filter(|id| id.starts_with("MPRE"))?;
    Some(AlbumSummary {
        browse_id,
        title: text(value, "title")?,
        artists: names(value, "artists"),
        year: text(value, "year"),
        thumbnail_url: thumbnail(value),
        kind: release_kind(text(value, "type")),
    })
}

fn artist_summary(value: &Value) -> Option<ArtistSummary> {
    let first = list(value, "artists").first();
    Some(ArtistSummary {
        channel_id: text(value, "browseId").or_else(|| first.and_then(|a| text(a, "id")))?,
        name: text(value, "artist")
            .or_else(|| text(value, "title"))
            .or_else(|| first.and_then(|a| text(a, "name")))?,
        thumbnail_url: thumbnail(value),
    })
}

fn playlist_summary(value: &Value) -> Option<CatalogPlaylistSummary> {
    let playlist_id = text(value, "playlistId")
        .or_else(|| text(value, "browseId").map(|id| id.trim_start_matches("VL").to_string()))?;
    let author = match value.get("author") {
        Some(Value::String(name)) if !name.is_empty() => Some(name.clone()),
        Some(Value::Array(_)) => names(value, "author").into_iter().next(),
        Some(author @ Value::Object(_)) => text(author, "name"),
        _ => None,
    };
    let track_count =
        ["trackCount", "itemCount", "count"]
            .iter()
            .find_map(|key| match value.get(*key) {
                Some(Value::Number(n)) => n.as_u64().map(|n| n as u32),
                Some(Value::String(s)) => s.replace(',', "").parse().ok(),
                _ => None,
            });
    Some(CatalogPlaylistSummary {
        playlist_id,
        title: text(value, "title")?,
        author,
        thumbnail_url: thumbnail(value),
        track_count,
    })
}

/// A Home shelf entry carries no type, so it is told apart by its ids.
fn home_item(value: &Value) -> Option<CatalogItem> {
    if text(value, "videoId").is_some() {
        return track(value).map(CatalogItem::Track);
    }
    match text(value, "browseId") {
        Some(id) if id.starts_with("MPRE") => album_summary(value).map(CatalogItem::Album),
        Some(id) if id.starts_with("UC") => artist_summary(value).map(CatalogItem::Artist),
        _ => playlist_summary(value).map(CatalogItem::Playlist),
    }
}

fn search_item(value: &Value) -> Option<CatalogItem> {
    match text(value, "resultType")?.as_str() {
        "song" => track(value).map(CatalogItem::Track),
        "album" | "single" | "ep" => album_summary(value).map(CatalogItem::Album),
        "artist" => artist_summary(value).map(CatalogItem::Artist),
        "playlist" => playlist_summary(value).map(CatalogItem::Playlist),
        _ => None,
    }
}

pub struct CatalogService<S> {
    source: S,
}

impl<S: CatalogSource> CatalogService<S> {
    pub fn new(source: S) -> Self {
        Self { source }
    }

    pub fn source(&self) -> &S {
        &self.source
    }

    pub async fn home(&self) -> Result<Vec<HomeShelf>> {
        let shelves = self.source.home().await?;
        Ok(shelves
            .iter()
            .filter_map(|shelf| {
                let items: Vec<_> = list(shelf, "contents")
                    .iter()
                    .filter_map(home_item)
                    .collect();
                (!items.is_empty()).then(|| HomeShelf {
                    title: text(shelf, "title").unwrap_or_default(),
                    items,
                })
            })
            .collect())
    }

    pub async fn search(&self, query: &str, filter: Option<Filter>) -> Result<SearchResults> {
        let query = query.trim();
        let mut results = SearchResults::default();
        if query.is_empty() {
            return Ok(results);
        }
        for value in self.source.search(query, filter).await? {
            let is_top = value.get("category").and_then(Value::as_str) == Some("Top result");
            let Some(item) = search_item(&value) else {
                continue;
            };
            if is_top && results.top.is_none() {
                results.top = Some(item);
                continue;
            }
            match item {
                CatalogItem::Track(t) => results.songs.push(t),
                CatalogItem::Album(a) => results.albums.push(a),
                CatalogItem::Artist(a) => results.artists.push(a),
                CatalogItem::Playlist(p) => results.playlists.push(p),
            }
        }
        Ok(results)
    }

    pub async fn releases(&self, browse_id: &str, params: &str) -> Result<Vec<AlbumSummary>> {
        Ok(self
            .source
            .all_releases(browse_id, params)
            .await?
            .iter()
            .filter_map(album_summary)
            .collect())
    }

    pub async fn videos(&self, query: &str) -> Result<Vec<Track>> {
        let found = self.source.search(query, Some(Filter::Videos)).await?;
        Ok(found.iter().filter_map(track).collect())
    }

    /// What YouTube Music says a video is, such as `MUSIC_VIDEO_TYPE_OMV`.
    pub async fn video_kind(&self, video_id: &str) -> Result<Option<String>> {
        let song = self.source.song(video_id).await?;
        Ok(song
            .get("videoDetails")
            .and_then(|d| text(d, "musicVideoType")))
    }

    /// One video as a Track, for a pasted link.
    pub async fn track(&self, video_id: &str) -> Result<Track> {
        let song = self.source.song(video_id).await?;
        let details = song
            .get("videoDetails")
            .ok_or_else(|| AppError::new(Code::NotFound, "Video not found"))?;
        let title = text(details, "title")
            .ok_or_else(|| AppError::new(Code::Parse, "Video has no title"))?;
        Ok(Track {
            video_id: video_id.to_string(),
            title,
            artists: text(details, "author")
                .map(|a| vec![a.trim_end_matches(" - Topic").to_string()])
                .unwrap_or_default(),
            artist_id: text(details, "channelId"),
            album: None,
            duration_sec: text(details, "lengthSeconds")
                .and_then(|s| s.parse().ok())
                .unwrap_or(0),
            thumbnail_url: details
                .pointer("/thumbnail/thumbnails")
                .and_then(Value::as_array)
                .and_then(|list| list.last())
                .and_then(|t| text(t, "url")),
            explicit: false,
        })
    }

    pub async fn artist(&self, channel_id: &str) -> Result<ArtistPage> {
        let (page, releases) = tokio::join!(
            self.source.artist(channel_id),
            self.source.artist_releases(channel_id)
        );
        let page = page?;
        let name =
            text(&page, "name").ok_or_else(|| AppError::new(Code::NotFound, "Artist not found"))?;
        // Releases are a bonus: the header and top songs still render without them.
        let releases = releases.unwrap_or(Value::Null);
        let release_list = |key: &str, kind: &str| -> Vec<AlbumSummary> {
            releases
                .get(key)
                .map(|section| list(section, "results"))
                .unwrap_or_default()
                .iter()
                .filter_map(|value| {
                    let mut album = album_summary(value)?;
                    if value.get("type").is_none() {
                        album.kind = kind.to_string();
                    }
                    if album.artists.is_empty() {
                        album.artists = vec![name.clone()];
                    }
                    Some(album)
                })
                .collect()
        };
        let more = |key: &str| -> Option<More> {
            let section = releases.get(key)?;
            Some(More {
                browse_id: text(section, "browseId")?,
                params: text(section, "params")?,
            })
        };
        let (more_albums, more_singles) = (more("albums"), more("singles"));
        let albums = release_list("albums", "album");
        let singles = release_list("singles", "single");
        let top_songs = page
            .get("songs")
            .map(|songs| list(songs, "results"))
            .unwrap_or_default()
            .iter()
            .filter_map(track)
            .collect();
        Ok(ArtistPage {
            artist: ArtistSummary {
                channel_id: channel_id.to_string(),
                thumbnail_url: thumbnail(&page),
                name,
            },
            more_albums,
            more_singles,
            top_songs,
            albums,
            singles,
        })
    }

    pub async fn album(&self, browse_id: &str) -> Result<AlbumPage> {
        let value = self.source.album(browse_id).await?;
        let title = text(&value, "title")
            .ok_or_else(|| AppError::new(Code::NotFound, "Album not found"))?;
        let album = AlbumSummary {
            browse_id: browse_id.to_string(),
            title,
            artists: names(&value, "artists"),
            year: text(&value, "year"),
            thumbnail_url: thumbnail(&value),
            kind: release_kind(text(&value, "type")),
        };
        // Album rows have no artwork or album link of their own.
        let tracks = list(&value, "tracks")
            .iter()
            .filter_map(track)
            .map(|mut t| {
                t.album = Some(AlbumRef {
                    browse_id: Some(album.browse_id.clone()),
                    title: album.title.clone(),
                });
                t.thumbnail_url = t.thumbnail_url.or_else(|| album.thumbnail_url.clone());
                if t.artist_id.is_none() {
                    t.artist_id = list(&value, "artists").iter().find_map(|a| text(a, "id"));
                }
                t
            })
            .collect();
        Ok(AlbumPage { album, tracks })
    }

    pub async fn playlist(&self, playlist_id: &str) -> Result<CatalogPlaylistPage> {
        let value = self.source.playlist(playlist_id).await?;
        let title = text(&value, "title")
            .ok_or_else(|| AppError::new(Code::NotFound, "Catalog playlist not found"))?;
        let tracks: Vec<Track> = list(&value, "tracks").iter().filter_map(track).collect();
        let mut playlist = playlist_summary(&value).unwrap_or(CatalogPlaylistSummary {
            playlist_id: playlist_id.to_string(),
            title,
            author: None,
            thumbnail_url: thumbnail(&value),
            track_count: None,
        });
        playlist.playlist_id = playlist_id.to_string();
        playlist.track_count = Some(tracks.len() as u32);
        Ok(CatalogPlaylistPage { playlist, tracks })
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use serde_json::json;

    #[derive(Default)]
    pub struct Fake {
        pub home: Vec<Value>,
        pub search: Vec<Value>,
        pub artist: Value,
        pub releases: Value,
        pub album: Value,
        pub playlist: Value,
        pub error: Option<Code>,
    }

    impl Fake {
        fn check(&self) -> Result<()> {
            match self.error {
                Some(code) => Err(AppError::new(code, "boom")),
                None => Ok(()),
            }
        }
    }

    #[async_trait]
    impl CatalogSource for Fake {
        async fn home(&self) -> Result<Vec<Value>> {
            self.check()?;
            Ok(self.home.clone())
        }
        async fn search(&self, _: &str, _: Option<Filter>) -> Result<Vec<Value>> {
            self.check()?;
            Ok(self.search.clone())
        }
        async fn artist(&self, _: &str) -> Result<Value> {
            self.check()?;
            Ok(self.artist.clone())
        }
        async fn all_releases(&self, _: &str, _: &str) -> Result<Vec<Value>> {
            Ok(vec![serde_json::json!(
                { "title": "Old", "browseId": "MPREb_old", "type": "Album", "year": "1999" }
            )])
        }

        async fn song(&self, _: &str) -> Result<Value> {
            Ok(serde_json::json!({ "videoDetails": {
                "title": "Pasted", "author": "Someone - Topic", "channelId": "UC1",
                "lengthSeconds": "95",
                "thumbnail": { "thumbnails": [{ "url": "small" }, { "url": "large" }] }
            }}))
        }

        async fn artist_releases(&self, _: &str) -> Result<Value> {
            self.check()?;
            Ok(self.releases.clone())
        }
        async fn album(&self, _: &str) -> Result<Value> {
            self.check()?;
            Ok(self.album.clone())
        }
        async fn playlist(&self, _: &str) -> Result<Value> {
            self.check()?;
            Ok(self.playlist.clone())
        }
    }

    fn song(id: &str) -> Value {
        json!({ "videoId": id, "title": id, "artists": [{ "name": "A", "id": "UC1" }],
                "thumbnails": [{ "url": "small" }, { "url": "big" }], "duration": "3:05" })
    }

    #[test]
    fn raw_home_keeps_playlist_cards_and_the_next_page() {
        let mut raw = json!({ "continuationContents": { "sectionListContinuation": {
            "contents": [{ "musicCarouselShelfRenderer": {
                "header": { "musicCarouselShelfBasicHeaderRenderer": {
                    "title": { "runs": [{ "text": "Today's Hits" }] } } },
                "contents": [{ "musicTwoRowItemRenderer": { "title": { "runs": [{
                    "text": "Hits",
                    "navigationEndpoint": { "browseEndpoint": {
                        "browseId": "VLPL123",
                        "browseEndpointContextSupportedConfigs": {
                            "browseEndpointContextMusicConfig": {
                                "pageType": "MUSIC_PAGE_TYPE_PLAYLIST" } } } } }] } } }]
            } }],
            "continuations": [{ "nextContinuationData": { "continuation": "next" } }]
        } } });
        lift_page_types(&mut raw);
        let (shelves, next) = home_page(&raw).unwrap();
        assert_eq!(shelves[0]["contents"][0]["playlistId"], "PL123");
        assert_eq!(next.as_deref(), Some("next"));
    }

    #[tokio::test]
    async fn home_maps_each_item_type_and_drops_broken_items() {
        let service = CatalogService::new(Fake {
            home: vec![
                json!({ "title": "Mixed", "contents": [
                    song("v1"),
                    { "title": "Al", "browseId": "MPREb_1", "type": "Single", "year": "2020" },
                    { "title": "Ar", "browseId": "UC9" },
                    { "title": "Pl", "playlistId": "PL1", "count": "12" },
                    { "videoId": "no-title" },
                    { "nothing": true },
                ]}),
                json!({ "title": "Text shelf", "contents": "just prose" }),
            ],
            ..Default::default()
        });
        let home = service.home().await.unwrap();
        assert_eq!(home.len(), 1);
        let items = &home[0].items;
        assert_eq!(items.len(), 4);
        assert!(matches!(&items[0], CatalogItem::Track(t)
            if t.duration_sec == 185 && t.thumbnail_url.as_deref() == Some("big")));
        assert!(matches!(&items[1], CatalogItem::Album(a) if a.kind == "single"));
        assert!(matches!(&items[2], CatalogItem::Artist(a) if a.channel_id == "UC9"));
        assert!(matches!(&items[3], CatalogItem::Playlist(p) if p.track_count == Some(12)));
    }

    #[tokio::test]
    async fn search_separates_the_top_result_and_groups_the_rest() {
        let mut top = song("top");
        top["category"] = json!("Top result");
        top["resultType"] = json!("song");
        let mut second = song("s2");
        second["resultType"] = json!("song");
        let service = CatalogService::new(Fake {
            search: vec![
                top,
                second,
                json!({ "resultType": "album", "browseId": "MPREb_2", "title": "Al" }),
                json!({ "resultType": "artist", "browseId": "UC2", "artist": "Ar" }),
                json!({ "resultType": "playlist", "browseId": "VLPL2", "title": "Pl" }),
                json!({ "resultType": "video", "videoId": "x", "title": "x" }),
                json!({ "resultType": "song" }),
            ],
            ..Default::default()
        });
        let results = service.search("q", None).await.unwrap();
        assert!(matches!(results.top, Some(CatalogItem::Track(t)) if t.video_id == "top"));
        assert_eq!(results.songs.len(), 1);
        assert_eq!(results.albums[0].browse_id, "MPREb_2");
        assert_eq!(results.artists[0].name, "Ar");
        assert_eq!(results.playlists[0].playlist_id, "PL2");
    }

    #[tokio::test]
    async fn blank_query_does_not_reach_the_source() {
        let service = CatalogService::new(Fake {
            error: Some(Code::Network),
            ..Default::default()
        });
        assert_eq!(
            service.search("  ", None).await.unwrap(),
            SearchResults::default()
        );
    }

    #[tokio::test]
    async fn album_tracks_inherit_album_and_artwork() {
        let service = CatalogService::new(Fake {
            album: json!({ "title": "Al", "thumbnails": [{ "url": "art" }],
            "artists": [{ "name": "A", "id": "UC1" }],
            "tracks": [
                { "videoId": "v1", "title": "One", "album": "Al", "duration_seconds": 60 },
                { "title": "no id" },
                { "videoId": "v2", "title": "Gone", "isAvailable": false },
            ]}),
            ..Default::default()
        });
        let page = service.album("MPREb_1").await.unwrap();
        assert_eq!(page.tracks.len(), 1);
        assert_eq!(page.tracks[0].thumbnail_url.as_deref(), Some("art"));
        assert_eq!(
            page.tracks[0].album.as_ref().unwrap().browse_id.as_deref(),
            Some("MPREb_1")
        );
        assert_eq!(page.tracks[0].artist_id.as_deref(), Some("UC1"));
    }

    #[tokio::test]
    async fn artist_page_combines_top_songs_and_releases() {
        let service = CatalogService::new(Fake {
            artist: json!({ "name": "Ar", "songs": { "results": [song("v1"), {}] } }),
            releases: json!({
                "albums": { "results": [{ "title": "Al", "browseId": "MPREb_1" }] },
                "singles": { "results": [{ "title": "Si", "browseId": "MPREb_2" }] },
            }),
            ..Default::default()
        });
        let page = service.artist("UC1").await.unwrap();
        assert_eq!(page.top_songs.len(), 1);
        assert_eq!(page.albums[0].artists, vec!["Ar"]);
        assert_eq!(page.singles[0].kind, "single");
    }

    #[tokio::test]
    async fn missing_pages_are_not_found() {
        let service = CatalogService::new(Fake::default());
        assert_eq!(service.album("x").await.unwrap_err().code, Code::NotFound);
        assert_eq!(service.artist("x").await.unwrap_err().code, Code::NotFound);
        assert_eq!(
            service.playlist("x").await.unwrap_err().code,
            Code::NotFound
        );
    }

    #[tokio::test]
    async fn playlist_counts_its_playable_tracks() {
        let service = CatalogService::new(Fake {
            playlist: json!({ "id": "PL1", "title": "Pl", "tracks": [song("a"), {}] }),
            ..Default::default()
        });
        let page = service.playlist("PL1").await.unwrap();
        assert_eq!(page.playlist.track_count, Some(1));
        assert_eq!(page.tracks.len(), 1);
    }

    #[test]
    fn reads_the_top_result_card() {
        let raw = |target: Value, subtitle: Value| {
            json!({ "contents": { "tabbedSearchResultsRenderer": { "tabs": [{ "tabRenderer": {
            "content": { "sectionListRenderer": { "contents": [{ "musicCardShelfRenderer": {
                "title": { "runs": [{ "text": "Name", "navigationEndpoint": target }] },
                "subtitle": { "runs": subtitle },
            }}]}}}}]}}})
        };
        let browse = |id: &str, page: &str| {
            json!({ "browseEndpoint": { "browseId": id, "browseEndpointContextSupportedConfigs": {
                "browseEndpointContextMusicConfig": { "pageType": page } } } })
        };
        let item = |target, subtitle| search_item(&top_card(&raw(target, subtitle)).unwrap());

        let artist = item(browse("UC1", "MUSIC_PAGE_TYPE_ARTIST"), json!([]));
        assert!(matches!(artist, Some(CatalogItem::Artist(a)) if a.name == "Name"));

        let album = item(
            browse("MPREb_1", "MUSIC_PAGE_TYPE_ALBUM"),
            json!([{ "text": "Album" }, { "text": "2013" }]),
        );
        assert!(matches!(album, Some(CatalogItem::Album(a)) if a.year.as_deref() == Some("2013")));

        let song = item(
            json!({ "watchEndpoint": { "videoId": "v1" } }),
            json!([{ "text": "Video" }, { "text": "4:24" }]),
        );
        assert!(matches!(song, Some(CatalogItem::Track(t)) if t.duration_sec == 264));
        assert_eq!(top_card(&json!({})), None);
    }

    #[tokio::test]
    async fn source_errors_pass_through() {
        let service = CatalogService::new(Fake {
            error: Some(Code::Network),
            ..Default::default()
        });
        assert_eq!(service.home().await.unwrap_err().code, Code::Network);
    }

    #[tokio::test]
    async fn a_pasted_video_and_a_full_discography() {
        let catalog = CatalogService::new(Fake::default());
        let track = catalog.track("v").await.unwrap();
        assert_eq!(track.artists, ["Someone"]);
        assert_eq!(
            (track.duration_sec, track.thumbnail_url.as_deref()),
            (95, Some("large"))
        );
        let all = catalog.releases("UC1", "p").await.unwrap();
        assert_eq!(all[0].title, "Old");
    }

    #[test]
    fn reads_every_release_card_of_a_discography_page() {
        let raw: Value =
            serde_json::from_str(include_str!("../tests/fixtures/ytmusic/releases.json")).unwrap();
        let albums: Vec<_> = release_cards(&raw)
            .iter()
            .filter_map(album_summary)
            .collect();
        assert!(!albums.is_empty());
        assert!(albums
            .iter()
            .all(|a| a.browse_id.starts_with("MPRE") && !a.title.is_empty()));
    }
}
