//! What Spotify makes for the user, read the way its web player reads it: the sections of
//! its Home, and any playlist they lead to. Nothing is written to the account (ADR-0035).

use std::collections::HashSet;

use serde_json::{json, Value};

use super::account::{changed, names, picture, signed_out, song, Account, Wire, SONGS_AT_ONCE};
use super::{sync, text, MAX_ITEMS};
use crate::error::{AppError, Code, Result};
use crate::model::*;
use crate::settings::Language;

/// Cards asked for in each section.
const CARDS: u32 = 20;

/// Section names come in the language of the request.
fn languages(language: Language) -> &'static str {
    match language {
        Language::Vi => "vi-VN,vi;q=0.9,en;q=0.5",
        Language::En => "en",
    }
}

impl<W: Wire> Account<W> {
    /// The sections of Spotify's own Home, in its order. It picks them by the hour, so it
    /// is told the time zone (`Asia/Ho_Chi_Minh`).
    pub async fn home(&self, language: Language, time_zone: &str) -> Result<Vec<HomeShelf>> {
        let variables = json!({
            "homeEndUserIntegration": "INTEGRATION_WEB_PLAYER",
            "timeZone": time_zone,
            "sp_t": "",
            "facet": "",
            "sectionItemsLimit": CARDS,
            "includeEpisodeContentRatingsV2": false,
        });
        let languages = Some(languages(language));
        let answer = self.signed(|sp_dc| async move {
            self.query_in(&sp_dc, "home", variables, languages).await
        });
        sections(&answer.await?)
    }

    /// A playlist with all its songs, whether or not it is in the account's library.
    pub async fn open(&self, uri: &str) -> Result<CatalogPlaylistPage> {
        self.signed(|sp_dc| async move { self.whole(&sp_dc, uri).await })
            .await
    }

    async fn whole(&self, sp_dc: &str, uri: &str) -> Result<CatalogPlaylistPage> {
        let mut tracks = Vec::new();
        let mut read = 0;
        let mut head = Value::Null;
        while read < MAX_ITEMS {
            let variables = json!({
                "uri": uri,
                "offset": read,
                "limit": SONGS_AT_ONCE,
                "enableWatchFeedEntrypoint": false,
            });
            let answer = self.query(sp_dc, "fetchPlaylist", variables).await?;
            let list = &answer["playlistV2"];
            let kind = list["__typename"].as_str().unwrap_or("Playlist");
            if list.is_null() || kind != "Playlist" {
                return Err(AppError::new(
                    Code::NotFound,
                    "Spotify does not show this playlist",
                ));
            }
            let entries = list["content"]["items"]
                .as_array()
                .ok_or_else(|| changed("fetchPlaylist"))?;
            read += entries.len();
            let songs = entries
                .iter()
                .map(|entry| &entry["itemV2"]["data"])
                .filter(|data| data["__typename"] == "Track")
                .filter_map(|data| song(data, ""));
            tracks.extend(songs.map(|(uri, item)| sync::shown(&item, &uri)));
            let more = !entries.is_empty()
                && list["content"]["totalCount"]
                    .as_u64()
                    .is_some_and(|total| (read as u64) < total);
            if head.is_null() {
                head = list.clone();
            }
            if !more {
                break;
            }
        }
        let some = |text: String| Some(text).filter(|t| !t.is_empty());
        Ok(CatalogPlaylistPage {
            playlist: CatalogPlaylistSummary {
                playlist_id: uri.to_string(),
                title: some(text(&head, "name")).unwrap_or_else(|| "Spotify".into()),
                author: some(text(&head["ownerV2"]["data"], "name")),
                thumbnail_url: picture(&head["images"]["items"][0]),
                track_count: Some(tracks.len() as u32),
            },
            tracks,
        })
    }

    /// Asks with the session, which is forgotten once Spotify refuses it.
    async fn signed<T, F>(&self, ask: impl FnOnce(String) -> F) -> Result<T>
    where
        F: std::future::Future<Output = Result<T>>,
    {
        let session = self.session().ok_or_else(signed_out)?;
        let answer = ask(session.sp_dc().to_string()).await;
        if answer.as_ref().is_err_and(|e| e.code == Code::SignedOut) {
            self.sign_out().await?;
        }
        answer
    }
}

/// A section without a name of its own only repeats others, and is left out.
fn sections(answer: &Value) -> Result<Vec<HomeShelf>> {
    let sections = answer
        .pointer("/home/sectionContainer/sections/items")
        .and_then(Value::as_array)
        .ok_or_else(|| changed("home"))?;
    Ok(sections
        .iter()
        .filter_map(|section| {
            let title = text(&section["data"]["title"], "transformedLabel");
            let mut seen = HashSet::new();
            let items: Vec<_> = section["sectionItems"]["items"]
                .as_array()?
                .iter()
                .filter_map(card)
                .filter(|item| seen.insert(item.id().to_string()))
                .collect();
            (!title.is_empty() && !items.is_empty()).then(|| HomeShelf {
                id: Some(text(section, "uri")).filter(|uri| !uri.is_empty()),
                regional: regional(section, &items),
                title,
                items,
            })
        })
        .collect())
}

/// What Spotify calls its sections for everybody in a country, in the languages Kumo asks in.
const FOR_ALL: [&str; 8] = [
    "popular",
    "trending",
    "charts",
    "featured charts",
    "phổ biến",
    "nổi tiếng",
    "thịnh hành",
    "bảng xếp hạng",
];

/// Whether a section is made for the country of the account and not for its user: it has
/// such a name, or holds only playlists of Spotify's editors.
fn regional(section: &Value, items: &[CatalogItem]) -> bool {
    let data = &section["data"];
    // The name in English before anything was put in it, as `More like {0}`.
    let base = text(&data["title"], "translatedBaseText").to_lowercase();
    if data["__typename"] != "HomeGenericSectionData" || base.contains('{') {
        return false;
    }
    let ids = || items.iter().map(CatalogItem::id);
    if ids().any(|id| id.starts_with("spotify:playlist:37i9dQZF1E")) {
        return false;
    }
    let shown = text(&data["title"], "transformedLabel").to_lowercase();
    let named = |name: &str| {
        FOR_ALL
            .iter()
            .any(|all| name.starts_with(all) || name.ends_with(all))
    };
    named(&base) || named(&shown) || ids().all(|id| id.starts_with("spotify:playlist:37i9dQZF1D"))
}

/// Podcasts, audiobooks and what the account may not open have no card.
fn card(entry: &Value) -> Option<CatalogItem> {
    let data = &entry["content"]["data"];
    let kind = data["__typename"].as_str().or_else(|| {
        let wrapper = entry["content"]["__typename"].as_str()?;
        wrapper.strip_suffix("ResponseWrapper")
    })?;
    let uri = [text(data, "uri"), text(entry, "uri")]
        .into_iter()
        .find(|uri| uri.starts_with("spotify:"))?;
    let title = Some(text(data, "name")).filter(|name| !name.is_empty());
    Some(match kind {
        "Playlist" => CatalogItem::Playlist(CatalogPlaylistSummary {
            playlist_id: uri,
            title: title?,
            author: Some(text(&data["ownerV2"]["data"], "name")).filter(|name| !name.is_empty()),
            thumbnail_url: picture(&data["images"]["items"][0]),
            track_count: None,
        }),
        "Album" => CatalogItem::Album(AlbumSummary {
            browse_id: uri,
            title: title?,
            artists: names(&data["artists"]),
            year: None,
            thumbnail_url: picture(&data["coverArt"]),
            kind: match data["albumType"].as_str() {
                Some("SINGLE") => "single",
                Some("EP") => "ep",
                _ => "album",
            }
            .into(),
        }),
        "Artist" => CatalogItem::Artist(ArtistSummary {
            channel_id: uri,
            name: Some(text(&data["profile"], "name")).filter(|name| !name.is_empty())?,
            thumbnail_url: picture(&data["visuals"]["avatarImage"]),
        }),
        "Track" => {
            let (uri, item) = song(data, &uri)?;
            CatalogItem::Track(sync::shown(&item, &uri))
        }
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn is_regional(kind: &str, title: &str, base: Value, ids: &[&str]) -> bool {
        let playlist = |id: &&str| {
            let uri = format!("spotify:playlist:{id}");
            json!({ "uri": uri, "content": { "data": {
                "__typename": "Playlist", "name": "P", "uri": uri } } })
        };
        let answer = json!({ "home": { "sectionContainer": { "sections": { "items": [{
            "uri": "spotify:section:1",
            "data": { "__typename": kind,
                      "title": { "transformedLabel": title, "translatedBaseText": base } },
            "sectionItems": { "items": ids.iter().map(playlist).collect::<Vec<_>>() },
        }] } } } });
        sections(&answer).unwrap()[0].regional
    }

    #[test]
    fn tells_what_is_for_a_country_from_what_is_for_the_user() {
        let generic = "HomeGenericSectionData";
        let editors = ["37i9dQZF1DX1", "37i9dQZF1DW2"];
        let brazil = "Bom dia com os maiores hits do Brasil!";
        assert!(is_regional(generic, brazil, Value::Null, &editors));
        assert!(is_regional(
            generic,
            "Bảng xếp hạng",
            Value::Null,
            &["viral"]
        ));
        assert!(is_regional(
            generic,
            "Nghệ sĩ",
            json!("Popular artists"),
            &["x"]
        ));
        // Made for the user, though an editors' playlist is among them.
        let mixed = ["37i9dQZF1E37DailyMix01", "37i9dQZF1DX1"];
        assert!(!is_regional(generic, "Dành cho bạn", Value::Null, &mixed));
        assert!(!is_regional(
            generic,
            "Giống Ana",
            json!("More like {0}"),
            &editors
        ));
        assert!(!is_regional(
            "HomeRecentlyPlayedSectionData",
            "Gần đây",
            Value::Null,
            &editors
        ));
        assert!(!is_regional(
            generic,
            "Của Bo",
            Value::Null,
            &["own", "37i9dQZF1DX1"]
        ));
    }
}
