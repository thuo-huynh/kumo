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
                title,
                items,
            })
        })
        .collect())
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
