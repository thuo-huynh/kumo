use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AlbumRef {
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub browse_id: Option<String>,
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Track {
    pub video_id: String,
    pub title: String,
    #[serde(default)]
    pub artists: Vec<String>,
    /// Channel id of the first Artist, used by "go to Artist".
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub artist_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub album: Option<AlbumRef>,
    /// 0 when the Catalog does not say.
    #[serde(default)]
    pub duration_sec: u32,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub thumbnail_url: Option<String>,
    #[serde(default)]
    pub explicit: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AlbumSummary {
    pub browse_id: String,
    pub title: String,
    #[serde(default)]
    pub artists: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub year: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub thumbnail_url: Option<String>,
    /// "album" | "single" | "ep"
    pub kind: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtistSummary {
    pub channel_id: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub thumbnail_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogPlaylistSummary {
    pub playlist_id: String,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub author: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub thumbnail_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub track_count: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum CatalogItem {
    Track(Track),
    Album(AlbumSummary),
    Artist(ArtistSummary),
    Playlist(CatalogPlaylistSummary),
}

impl CatalogItem {
    pub fn id(&self) -> &str {
        match self {
            Self::Track(track) => &track.video_id,
            Self::Album(album) => &album.browse_id,
            Self::Artist(artist) => &artist.channel_id,
            Self::Playlist(playlist) => &playlist.playlist_id,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HomeShelf {
    /// What Spotify calls it whatever the language; YouTube Music has only the title.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub id: Option<String>,
    pub title: String,
    pub items: Vec<CatalogItem>,
    /// What Spotify shows to everybody in the country of the account.
    #[serde(skip_serializing_if = "std::ops::Not::not", default)]
    pub regional: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SearchResults {
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub top: Option<CatalogItem>,
    pub songs: Vec<Track>,
    pub albums: Vec<AlbumSummary>,
    pub artists: Vec<ArtistSummary>,
    pub playlists: Vec<CatalogPlaylistSummary>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtistPage {
    pub artist: ArtistSummary,
    pub top_songs: Vec<Track>,
    pub albums: Vec<AlbumSummary>,
    pub singles: Vec<AlbumSummary>,
    /// Of a channel that is no Artist mostly; YouTube Music does not say how long they are.
    #[serde(default)]
    pub videos: Vec<Track>,
    #[serde(default)]
    pub playlists: Vec<CatalogPlaylistSummary>,
    /// Present when the Artist has more albums than shown.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub more_albums: Option<More>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub more_singles: Option<More>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AlbumPage {
    pub album: AlbumSummary,
    pub tracks: Vec<Track>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CatalogPlaylistPage {
    pub playlist: CatalogPlaylistSummary,
    pub tracks: Vec<Track>,
}

/// Where the rest of a list is.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct More {
    pub browse_id: String,
    pub params: String,
}
