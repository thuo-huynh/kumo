//! Where candidate Tracks come from. See docs/adr/0014-radio-data-sources.md.

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::catalog::YtMusicSource;
use crate::error::{AppError, Code, Result};
use crate::model::{AlbumRef, Track};

/// What a radio starts from.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Seed {
    Track {
        video_id: String,
    },
    Artist {
        channel_id: String,
    },
    Album {
        browse_id: String,
    },
    /// A genre or a mood.
    Category {
        params: String,
    },
}

impl Seed {
    /// False only for a Track that is not a YouTube video (ADR-0019).
    pub fn is_known_to_youtube(&self) -> bool {
        !matches!(self, Self::Track { video_id } if !crate::origin::is_youtube(video_id))
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Category {
    /// The Catalog's heading, such as genres or moods.
    pub group: String,
    pub title: String,
    pub params: String,
}

/// The recommendation source; faked in tests.
#[async_trait]
pub trait Suggestions: Send + Sync {
    /// Tracks like `seed`, closest first.
    async fn similar(&self, seed: &Seed) -> Result<Vec<Track>>;
    async fn categories(&self) -> Result<Vec<Category>>;
}

/// Editorial playlists read for one category.
const CATEGORY_PLAYLISTS: usize = 2;

fn unexpected(what: &str) -> AppError {
    AppError::new(Code::Parse, format!("Unexpected {what} response"))
}

/// The first of every `key` anywhere in `value`, in document order. The other version
/// of a song (`counterpart`) is not another song.
fn all<'a>(value: &'a Value, key: &str, found: &mut Vec<&'a Value>) {
    match value {
        Value::Object(map) => {
            for (name, inner) in map {
                if name == key {
                    found.push(inner);
                } else if name != "counterpart" {
                    all(inner, key, found);
                }
            }
        }
        Value::Array(list) => list.iter().for_each(|v| all(v, key, found)),
        _ => {}
    }
}

fn every<'a>(value: &'a Value, key: &str) -> Vec<&'a Value> {
    let mut found = Vec::new();
    all(value, key, &mut found);
    found
}

fn text<'a>(value: &'a Value, pointer: &str) -> Option<&'a str> {
    value.pointer(pointer)?.as_str().filter(|s| !s.is_empty())
}

fn seconds(clock: &str) -> u32 {
    clock
        .split(':')
        .try_fold(0u32, |total, part| {
            part.parse::<u32>().ok().map(|n| total * 60 + n)
        })
        .unwrap_or(0)
}

fn track(item: &Value) -> Option<Track> {
    let runs = item.pointer("/longBylineText/runs")?.as_array()?;
    let mut parts = runs.split(|r| text(r, "/text") == Some(" • "));
    let mut artists = Vec::new();
    let mut artist_id = None;
    for run in parts.next().unwrap_or_default() {
        let name = text(run, "/text")?;
        if matches!(name, ", " | " & ") {
            continue;
        }
        artists.push(name.to_string());
        artist_id = artist_id
            .or_else(|| text(run, "/navigationEndpoint/browseEndpoint/browseId").map(String::from));
    }
    let album = parts.flatten().find_map(|run| {
        let id = text(run, "/navigationEndpoint/browseEndpoint/browseId")?;
        id.starts_with("MPRE").then(|| AlbumRef {
            browse_id: Some(id.into()),
            title: text(run, "/text").unwrap_or_default().into(),
        })
    });
    Some(Track {
        video_id: text(item, "/videoId")?.into(),
        title: text(item, "/title/runs/0/text")?.into(),
        artists,
        artist_id,
        album,
        duration_sec: text(item, "/lengthText/runs/0/text").map_or(0, seconds),
        thumbnail_url: item
            .pointer("/thumbnail/thumbnails")
            .and_then(Value::as_array)
            .and_then(|t| t.last())
            .and_then(|t| text(t, "/url"))
            .map(String::from),
        explicit: every(item, "iconType")
            .iter()
            .any(|v| v.as_str() == Some("MUSIC_EXPLICIT_BADGE")),
    })
}

/// The Tracks of a `next` response.
pub fn panel_tracks(raw: &Value) -> Vec<Track> {
    every(raw, "playlistPanelVideoRenderer")
        .into_iter()
        .filter_map(track)
        .collect()
}

pub fn categories(raw: &Value) -> Vec<Category> {
    every(raw, "gridRenderer")
        .into_iter()
        .flat_map(|grid| {
            let group =
                text(grid, "/header/gridHeaderRenderer/title/runs/0/text").unwrap_or_default();
            every(grid, "musicNavigationButtonRenderer")
                .into_iter()
                .filter_map(move |button| {
                    Some(Category {
                        group: group.into(),
                        title: text(button, "/buttonText/runs/0/text")?.into(),
                        params: text(button, "/clickCommand/browseEndpoint/params")?.into(),
                    })
                })
        })
        .collect()
}

/// The playlists of a category page, the Catalog's own (`RDCLAK`) before the public ones.
pub fn category_playlists(raw: &Value) -> Vec<String> {
    let mut ids: Vec<String> = every(raw, "browseId")
        .into_iter()
        .filter_map(|v| v.as_str()?.strip_prefix("VL"))
        .map(String::from)
        .collect();
    ids.sort_by_key(|id| !id.starts_with("RDCLAK"));
    ids.dedup();
    ids
}

/// The radio of an Artist page.
pub fn artist_radio(raw: &Value) -> Option<&str> {
    every(raw, "startRadioButton")
        .into_iter()
        .find_map(|b| every(b, "playlistId").first().and_then(|v| v.as_str()))
}

/// The playlist id of an Album page.
pub fn album_playlist(raw: &Value) -> Option<&str> {
    text(raw, "/microformat/microformatDataRenderer/urlCanonical")?
        .split_once("list=")
        .map(|(_, id)| id)
}

/// Takes one from each list in turn.
pub fn interleave(lists: Vec<Vec<Track>>) -> Vec<Track> {
    let mut lists: Vec<_> = lists.into_iter().map(Vec::into_iter).collect();
    let mut mixed = Vec::new();
    loop {
        let before = mixed.len();
        mixed.extend(lists.iter_mut().filter_map(Iterator::next));
        if mixed.len() == before {
            return mixed;
        }
    }
}

impl YtMusicSource {
    async fn panel(&self, playlist_id: &str, video_id: Option<&str>) -> Result<Vec<Track>> {
        let mut body = json!({
            "playlistId": playlist_id,
            "params": "wAEB",
            "isAudioOnly": true,
            "enablePersistentPlaylistPanel": true,
        });
        if let Some(id) = video_id {
            body["videoId"] = id.into();
        }
        Ok(panel_tracks(&self.raw("next", body).await?))
    }
}

#[async_trait]
impl Suggestions for YtMusicSource {
    async fn similar(&self, seed: &Seed) -> Result<Vec<Track>> {
        match seed {
            Seed::Track { video_id } => {
                self.panel(&format!("RDAMVM{video_id}"), Some(video_id))
                    .await
            }
            Seed::Artist { channel_id } => {
                let page = self
                    .raw("browse", json!({ "browseId": channel_id }))
                    .await?;
                let id = artist_radio(&page).ok_or_else(|| unexpected("Artist"))?;
                self.panel(id, None).await
            }
            Seed::Album { browse_id } => {
                let page = self.raw("browse", json!({ "browseId": browse_id })).await?;
                let id = album_playlist(&page).ok_or_else(|| unexpected("Album"))?;
                self.panel(&format!("RDAMPL{id}"), None).await
            }
            Seed::Category { params } => {
                let page = self
                    .raw(
                        "browse",
                        json!({ "browseId": "FEmusic_moods_and_genres_category", "params": params }),
                    )
                    .await?;
                let mut lists = Vec::new();
                for id in category_playlists(&page).iter().take(CATEGORY_PLAYLISTS) {
                    lists.push(self.panel(id, None).await?);
                }
                if lists.is_empty() {
                    return Err(unexpected("category"));
                }
                Ok(interleave(lists))
            }
        }
    }

    async fn categories(&self) -> Result<Vec<Category>> {
        let raw = self
            .raw("browse", json!({ "browseId": "FEmusic_moods_and_genres" }))
            .await?;
        Ok(categories(&raw))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> Value {
        let path = format!(
            "{}/tests/fixtures/radio/{name}.json",
            env!("CARGO_MANIFEST_DIR")
        );
        serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
    }

    #[test]
    fn reads_the_tracks_of_a_radio() {
        let tracks = panel_tracks(&fixture("next"));
        // The other version of a song is not another one.
        assert_eq!(tracks.len(), 4);
        let video = &tracks[0];
        assert_eq!(
            (video.video_id.as_str(), video.title.as_str()),
            ("dQw4w9WgXcQ", "Never Gonna Give You Up")
        );
        assert_eq!(video.artists, ["Rick Astley"]);
        assert_eq!(video.duration_sec, 214);
        assert!(video.album.is_none() && !video.explicit);
        assert!(video.thumbnail_url.is_some());
        assert_eq!(tracks[1].album.as_ref().unwrap().title, "Ayo");
        assert_eq!(tracks[2].artists, ["Summer Walker", "J. Cole"]);
        assert!(tracks[2].explicit && tracks[2].artist_id.as_deref().unwrap().starts_with("UC"));
    }

    #[test]
    fn reads_moods_genres_and_their_playlists() {
        let found = categories(&fixture("moods"));
        assert_eq!(found.len(), 4);
        assert_eq!(found[0].group, "Moods & moments");
        assert_eq!(found[2].group, "Genres");
        assert!(found.iter().all(|c| !c.params.is_empty()));
        let lists = category_playlists(&fixture("category"));
        assert!(lists[0].starts_with("RDCLAK"), "{lists:?}");
    }

    #[test]
    fn finds_the_radio_of_an_artist_and_an_album() {
        assert_eq!(
            artist_radio(&fixture("artist")),
            Some("RDEMt6MUSQI0t_Ts2EDUDWGRhQ")
        );
        assert!(album_playlist(&fixture("album"))
            .unwrap()
            .starts_with("OLAK5uy_"));
    }
}
