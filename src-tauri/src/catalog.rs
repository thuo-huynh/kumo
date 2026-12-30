//! Anonymous YouTube Music Catalog. `CatalogSource` returns ytmusicapi-shaped
//! JSON; `CatalogService` turns it into the domain model and drops broken items.

use async_trait::async_trait;
use serde_json::Value;
use ytmusicapi::{Error as YtError, SearchFilter, YTMusic};

use crate::browse::{self, Browser, Page};
use crate::error::{AppError, Code, Result};
use crate::model::*;
use crate::settings::Language;

#[async_trait]
pub trait CatalogSource: Send + Sync {
    /// The shelves of one of the pages Home is made of, named in a language.
    /// `country` is whose Charts to give; empty is where the network is.
    async fn shelves(&self, page: Page, language: Language, country: &str) -> Result<Vec<Value>>;
    /// A country's own Charts; empty where YouTube Music has none for it.
    async fn charts(&self, country: &str, language: Language) -> Result<Vec<Value>>;
    async fn search(&self, query: &str, filter: Option<Filter>) -> Result<Vec<Value>>;
    /// The artist header and top songs (`get_artist`).
    async fn artist(&self, channel_id: &str) -> Result<Value>;
    /// The channel: its name, picture and carousels, such as `albums` and `videos`.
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
    browser: Browser,
}

impl YtMusicSource {
    pub fn new() -> Result<Self> {
        Ok(Self {
            client: YTMusic::new().map_err(|e| map_error(e, false))?,
            browser: Browser::new()?,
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
    /// Not `get_home`: ytmusic-rs 0.1.1 looks for `pageType` in the wrong place, so its
    /// playlist and album cards come back without an id. It asks in English too.
    async fn shelves(&self, page: Page, language: Language, country: &str) -> Result<Vec<Value>> {
        self.browser.shelves(page, language, country).await
    }

    async fn charts(&self, country: &str, language: Language) -> Result<Vec<Value>> {
        self.browser.charts(country, language).await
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

    /// Not `get_channel`: ytmusic-rs 0.1.1 finds no name on an ordinary channel.
    async fn artist_releases(&self, channel_id: &str) -> Result<Value> {
        let body = [("browseId".to_string(), Value::from(channel_id))]
            .into_iter()
            .collect();
        self.client
            .debug_send_request("browse", body)
            .await
            .map(browse::channel)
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
        Some("single" | "đĩa đơn") => "single",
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

/// What a channel's carousel holds.
fn section<'a>(channel: &'a Value, key: &str) -> &'a [Value] {
    channel
        .get(key)
        .map(|section| list(section, "results"))
        .unwrap_or_default()
}

/// Cards for each country on Home.
const COUNTRY_ITEMS: usize = 20;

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

    /// Explore, YouTube Music's Home, then its Charts. What answers is shown without the
    /// rest; of two shelves with one name the first stays.
    pub async fn home(&self, language: Language, country: &str) -> Result<Vec<HomeShelf>> {
        let pages = Page::ALL.map(|page| self.source.shelves(page, language, country));
        let answers = futures_util::future::join_all(pages).await;
        if answers.iter().all(Result::is_err) {
            return Err(answers
                .into_iter()
                .find_map(Result::err)
                .unwrap_or_else(|| AppError::new(Code::Internal, "Home has no pages")));
        }
        let mut home: Vec<HomeShelf> = Vec::new();
        for (page, answer) in Page::ALL.into_iter().zip(answers) {
            let shelves = answer.unwrap_or_else(|e| {
                tracing::warn!("{page:?} is left off Home: {e}");
                Vec::new()
            });
            for shelf in &shelves {
                let title = text(shelf, "title").unwrap_or_default();
                let items: Vec<_> = list(shelf, "contents")
                    .iter()
                    .filter_map(home_item)
                    .collect();
                let same = |other: &HomeShelf| other.title.to_lowercase() == title.to_lowercase();
                if !items.is_empty() && !home.iter().any(same) {
                    home.push(HomeShelf {
                        id: None,
                        title,
                        items,
                        regional: false,
                    });
                }
            }
        }
        Ok(home)
    }

    /// What a country listens to: its playlists of videos, then its Artists. The Charts of
    /// some also have genres, albums and podcasts, which would bury both.
    pub async fn country(&self, country: &str, language: Language) -> Result<Vec<CatalogItem>> {
        let shelves = self.source.charts(country, language).await?;
        let mut items: Vec<CatalogItem> = Vec::new();
        for (at, shelf) in shelves.iter().enumerate() {
            let found = list(shelf, "contents").iter().filter_map(home_item);
            items.extend(found.filter(|item| match item {
                CatalogItem::Playlist(_) => at == 0,
                CatalogItem::Artist(_) => true,
                _ => false,
            }));
        }
        items.truncate(COUNTRY_ITEMS);
        Ok(items)
    }

    /// Whom the listeners of an Artist also like, as YouTube Music has it.
    pub async fn similar(&self, channel_id: &str) -> Result<Vec<ArtistSummary>> {
        let channel = self.source.artist_releases(channel_id).await?;
        Ok(section(&channel, "related")
            .iter()
            .filter_map(artist_summary)
            .filter(|artist| artist.channel_id != channel_id)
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
        let name = match (text(&page, "name"), &releases) {
            (Some(name), _) => name,
            // An ordinary channel has its name only there.
            (None, Ok(channel)) => text(channel, "title")
                .ok_or_else(|| AppError::new(Code::NotFound, "Artist not found"))?,
            (None, Err(e)) => return Err(e.clone()),
        };
        // Releases are a bonus: the header and top songs still render without them.
        let releases = releases.unwrap_or(Value::Null);
        let release_list = |key: &str, kind: &str| -> Vec<AlbumSummary> {
            section(&releases, key)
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
        let top_songs = section(&page, "songs").iter().filter_map(track).collect();
        let videos = section(&releases, "videos")
            .iter()
            .filter_map(track)
            .map(|mut video| {
                if video.artists.is_empty() {
                    video.artists = vec![name.clone()];
                    video.artist_id = Some(channel_id.to_string());
                }
                video
            })
            .collect();
        let playlists = section(&releases, "playlists")
            .iter()
            .filter_map(playlist_summary)
            .collect();
        Ok(ArtistPage {
            artist: ArtistSummary {
                channel_id: channel_id.to_string(),
                thumbnail_url: thumbnail(&page).or_else(|| thumbnail(&releases)),
                name,
            },
            more_albums,
            more_singles,
            top_songs,
            albums,
            singles,
            videos,
            playlists,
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
        /// A page that fails, or what it answers in place of nothing.
        pub explore: Option<Result<Vec<Value>>>,
        pub charts: Option<Result<Vec<Value>>>,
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
        async fn charts(&self, _: &str, _: Language) -> Result<Vec<Value>> {
            self.charts.clone().unwrap_or_else(|| Ok(Vec::new()))
        }
        async fn shelves(&self, page: Page, _: Language, _: &str) -> Result<Vec<Value>> {
            self.check()?;
            let other = match page {
                Page::Home => return Ok(self.home.clone()),
                Page::Explore => &self.explore,
                Page::Charts => &self.charts,
            };
            other.clone().unwrap_or_else(|| Ok(Vec::new()))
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
        let home = service.home(Language::En, "").await.unwrap();
        assert_eq!(home.len(), 1);
        let items = &home[0].items;
        assert_eq!(items.len(), 4);
        assert!(matches!(&items[0], CatalogItem::Track(t)
            if t.duration_sec == 185 && t.thumbnail_url.as_deref() == Some("big")));
        assert!(matches!(&items[1], CatalogItem::Album(a) if a.kind == "single"));
        assert!(matches!(&items[2], CatalogItem::Artist(a) if a.channel_id == "UC9"));
        assert!(matches!(&items[3], CatalogItem::Playlist(p) if p.track_count == Some(12)));
    }

    fn fixture(json: &str) -> Vec<Value> {
        browse::read(serde_json::from_str(json).unwrap()).unwrap().0
    }

    const EXPLORE: &str = include_str!("../tests/fixtures/ytmusic/explore.json");
    const HOME: &str = include_str!("../tests/fixtures/ytmusic/home.json");
    const CHARTS: &str = include_str!("../tests/fixtures/ytmusic/charts.json");

    fn titles(home: &[HomeShelf]) -> Vec<&str> {
        home.iter().map(|s| s.title.as_str()).collect()
    }

    #[tokio::test]
    async fn home_puts_explore_first_and_the_charts_last() {
        let service = CatalogService::new(Fake {
            explore: Some(Ok(fixture(EXPLORE))),
            home: fixture(HOME),
            charts: Some(Ok(fixture(CHARTS))),
            ..Default::default()
        });
        let home = service.home(Language::En, "").await.unwrap();
        let titles = titles(&home);
        // Moods, and shelves without anything that opens, are left out.
        assert_eq!(
            titles[..3],
            ["New albums & singles", "Trending", "New music videos"]
        );
        assert_eq!(titles[3], "#throwback");
        assert_eq!(titles[titles.len() - 2..], ["Video charts", "Top artists"]);
        assert!(matches!(&home[0].items[0], CatalogItem::Album(a)
            if a.title == "Bul Beni" && a.kind == "single" && a.artists == ["Emre Aydin"]));
        assert!(matches!(&home[1].items[0], CatalogItem::Track(t)
            if t.video_id == "zb_jvGxKKWc" && t.artists == ["Shawty", "Ebru Yaşar"]));
        assert!(matches!(&home[2].items[0], CatalogItem::Track(t)
            if t.video_id == "tzCUaUrEY54" && t.artists == ["Machiot Official"]));
        let artists = &home[home.len() - 1].items;
        assert!(matches!(&artists[0], CatalogItem::Artist(a)
            if a.name == "Blok3" && a.channel_id == "UCZpmeLoLLb3vmxgscRyLPgw"));
        assert!(
            matches!(&home[home.len() - 2].items[0], CatalogItem::Playlist(p)
            if p.playlist_id == "OLAK5uy_mFBgHnPi7PIkt7vlG84rCduzVjFtuHnpM")
        );
    }

    #[tokio::test]
    async fn a_country_has_its_playlists_and_then_its_artists() {
        let service = CatalogService::new(Fake {
            charts: Some(Ok(fixture(CHARTS))),
            ..Default::default()
        });
        let items = service.country("TR", Language::En).await.unwrap();
        let artists = items
            .iter()
            .position(|item| matches!(item, CatalogItem::Artist(_)))
            .unwrap();
        assert!(artists > 0);
        assert!(items[..artists]
            .iter()
            .all(|item| matches!(item, CatalogItem::Playlist(_))));
        assert!(items[artists..]
            .iter()
            .all(|item| matches!(item, CatalogItem::Artist(_))));
        assert!(items.len() <= COUNTRY_ITEMS);
    }

    #[tokio::test]
    async fn of_two_shelves_with_one_name_the_first_stays() {
        let shelf = |title: &str, id: &str| json!({ "title": title, "contents": [song(id)] });
        let service = CatalogService::new(Fake {
            explore: Some(Ok(vec![
                shelf("Trending", "explore"),
                json!({ "title": "Mine" }),
            ])),
            home: vec![shelf("trending", "home"), shelf("Mine", "mine")],
            ..Default::default()
        });
        let home = service.home(Language::En, "").await.unwrap();
        assert_eq!(titles(&home), ["Trending", "Mine"]);
        assert!(matches!(&home[0].items[0], CatalogItem::Track(t) if t.video_id == "explore"));
    }

    #[tokio::test]
    async fn home_shows_what_answers_and_fails_only_without_any() {
        let down = || Some(Err(AppError::new(Code::Network, "down")));
        let service = CatalogService::new(Fake {
            explore: down(),
            home: fixture(HOME),
            charts: down(),
            ..Default::default()
        });
        let home = service.home(Language::En, "").await.unwrap();
        assert_eq!(home[0].title, "#throwback");
    }

    #[tokio::test]
    async fn home_reads_cards_in_vietnamese() {
        let run = |text: &str, id: Option<&str>| match id {
            Some(id) => {
                json!({ "text": text, "navigationEndpoint": { "browseEndpoint": { "browseId": id } } })
            }
            None => json!({ "text": text }),
        };
        let link = |id: &str, page: &str| {
            json!({ "browseEndpoint": { "browseId": id, "browseEndpointContextSupportedConfigs": {
                "browseEndpointContextMusicConfig": { "pageType": page } } } })
        };
        let column = |runs: Value| json!({ "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": runs } } });
        let shelf = |title: &str, items: Value| {
            json!({ "musicCarouselShelfRenderer": {
                "header": { "musicCarouselShelfBasicHeaderRenderer": { "title": { "runs": [run(title, None)] } } },
                "contents": items,
            } })
        };
        let raw = json!({ "contents": { "singleColumnBrowseResultsRenderer": { "tabs": [{ "tabRenderer": {
            "content": { "sectionListRenderer": { "contents": [
                shelf("Đĩa đơn và đĩa nhạc mới", json!([{ "musicTwoRowItemRenderer": {
                    "title": { "runs": [{ "text": "Mới", "navigationEndpoint": link("MPREb_1", "MUSIC_PAGE_TYPE_ALBUM") }] },
                    "subtitle": { "runs": [run("Đĩa đơn", None), run(" • ", None), run("Ca sĩ", Some("UC1")), run(" và ", None), run("Bạn", Some("UC2"))] },
                } }])),
                shelf("Thịnh hành", json!([{ "musicResponsiveListItemRenderer": { "flexColumns": [
                    column(json!([{ "text": "Bài", "navigationEndpoint": { "watchEndpoint": { "videoId": "v1" } } }])),
                    column(json!([run("Ca sĩ", Some("UC1")), run(" • ", None), run("1,1\u{a0}Tr lượt xem", None)])),
                ] } }])),
                shelf("Đĩa nhạc được nghe nhiều nhất", json!([{ "musicResponsiveListItemRenderer": {
                    "navigationEndpoint": link("MPREb_2", "MUSIC_PAGE_TYPE_ALBUM"),
                    "flexColumns": [
                        column(json!([run("Hay", None)])),
                        column(json!([run("Ca sĩ", Some("UC1")), run(" • ", None), run("2026", None)])),
                    ],
                } }])),
                shelf("Chương trình podcast hàng đầu", json!([{ "musicResponsiveListItemRenderer": {
                    "navigationEndpoint": link("MPSPP1", "MUSIC_PAGE_TYPE_PODCAST_SHOW_DETAIL_PAGE"),
                    "flexColumns": [column(json!([run("Nói", None)]))],
                } }])),
            ] } } } }] } } });
        let service = CatalogService::new(Fake {
            home: browse::read(raw).unwrap().0,
            ..Default::default()
        });
        let home = service.home(Language::Vi, "").await.unwrap();
        assert_eq!(home.len(), 3);
        assert!(matches!(&home[0].items[0], CatalogItem::Album(a)
            if a.kind == "single" && a.artists == ["Ca sĩ", "Bạn"]));
        assert!(matches!(&home[1].items[0], CatalogItem::Track(t) if t.artists == ["Ca sĩ"]));
        assert!(matches!(&home[2].items[0], CatalogItem::Album(a)
            if a.title == "Hay" && a.artists == ["Ca sĩ"] && a.year.as_deref() == Some("2026")));
    }

    /// The page of an ordinary channel, as YouTube Music sends it.
    fn channel(shelves: Value) -> Value {
        browse::channel(json!({
            "header": { "musicVisualHeaderRenderer": {
                "title": { "runs": [{ "text": "Lofi Music" }] },
                "thumbnail": { "musicThumbnailRenderer": { "thumbnail": { "thumbnails": [{ "url": "banner" }] } } },
                "foregroundThumbnail": { "musicThumbnailRenderer": { "thumbnail": { "thumbnails": [{ "url": "face" }] } } },
            } },
            "contents": { "singleColumnBrowseResultsRenderer": { "tabs": [{ "tabRenderer": {
                "content": { "sectionListRenderer": { "contents": shelves } } } }] } },
        }))
    }

    fn carousel(title: &str, card: Value) -> Value {
        json!({ "musicCarouselShelfRenderer": {
            "header": { "musicCarouselShelfBasicHeaderRenderer": { "title": { "runs": [{ "text": title }] } } },
            "contents": [{ "musicTwoRowItemRenderer": card }],
        } })
    }

    #[tokio::test]
    async fn an_ordinary_channel_has_a_name_videos_and_playlists() {
        let service = CatalogService::new(Fake {
            artist: json!({ "name": null, "songs": { "browseId": null } }),
            releases: channel(json!([
                carousel(
                    "Videos",
                    json!({
                        "title": { "runs": [{ "text": "Raining in Osaka" }] },
                        "subtitle": { "runs": [{ "text": "Lofi Music" }, { "text": " • " }, { "text": "4.3M views" }] },
                        "navigationEndpoint": { "watchEndpoint": { "videoId": "q55" } },
                    })
                ),
                carousel(
                    "Playlists by Lofi Music",
                    json!({
                        "title": { "runs": [{ "text": "Rain", "navigationEndpoint": {
                            "browseEndpoint": { "browseId": "VLPL9" } } }] },
                    })
                ),
            ])),
            ..Default::default()
        });
        let page = service.artist("UC1").await.unwrap();
        assert_eq!(page.artist.name, "Lofi Music");
        assert_eq!(page.artist.thumbnail_url.as_deref(), Some("face"));
        assert_eq!(page.videos[0].video_id, "q55");
        assert_eq!(page.videos[0].artists, ["Lofi Music"]);
        assert_eq!(page.playlists[0].playlist_id, "PL9");
        assert!(page.top_songs.is_empty());
    }

    #[tokio::test]
    async fn a_channel_with_the_header_of_an_artist_still_shows_its_playlists() {
        let service = CatalogService::new(Fake {
            artist: json!({ "name": "Lofi Everyday", "thumbnails": [{ "url": "own" }] }),
            releases: channel(json!([carousel(
                "Playlists by Lofi Everyday",
                json!({
                    "title": { "runs": [{ "text": "Rain", "navigationEndpoint": {
                        "browseEndpoint": { "browseId": "VLPL9" } } }] },
                })
            )])),
            ..Default::default()
        });
        let page = service.artist("UC1").await.unwrap();
        assert_eq!(page.artist.name, "Lofi Everyday");
        assert_eq!(page.artist.thumbnail_url.as_deref(), Some("own"));
        assert_eq!(page.playlists.len(), 1);
    }

    #[tokio::test]
    async fn artists_that_fans_also_like_leave_out_the_one_asked_about() {
        let card = |name: &str, id: &str| {
            json!({ "musicTwoRowItemRenderer": { "title": { "runs": [{ "text": name,
                "navigationEndpoint": { "browseEndpoint": { "browseId": id } } }] } } })
        };
        let mut related = carousel("Fans might also like", json!({}));
        related["musicCarouselShelfRenderer"]["contents"] =
            json!([card("Me", "UC1"), card("Them", "UC2")]);
        let service = CatalogService::new(Fake {
            releases: channel(json!([related])),
            ..Default::default()
        });
        let similar = service.similar("UC1").await.unwrap();
        assert_eq!(similar.len(), 1);
        assert_eq!(
            (similar[0].name.as_str(), similar[0].channel_id.as_str()),
            ("Them", "UC2")
        );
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
        assert_eq!(
            service.home(Language::En, "").await.unwrap_err().code,
            Code::Network
        );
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
