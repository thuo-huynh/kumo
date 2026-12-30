//! What ytmusic-rs 0.1.1 does not read of YouTube Music's own pages: Explore, its Home and
//! its Charts in the language of the interface, and the page of a channel. The parsers give
//! items in the crate's shape, as `CatalogSource` does.

use serde_json::{json, Value};
use ytmusicapi::parsers::browsing::{parse_channel_contents, parse_mixed_content};

use crate::error::{AppError, Code, Result};
use crate::settings::Language;

/// The three pages Home is put together from, in the order they are shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Explore,
    Home,
    Charts,
}

impl Page {
    pub const ALL: [Page; 3] = [Page::Explore, Page::Home, Page::Charts];

    fn id(self) -> &'static str {
        match self {
            Page::Explore => "FEmusic_explore",
            Page::Home => "FEmusic_home",
            Page::Charts => "FEmusic_charts",
        }
    }
}

/// How many times Home is asked for more after its first page.
const MORE_PAGES: usize = 2;

/// What every request has in it.
fn request(language: Language, visitor: Option<&str>) -> Value {
    let mut client = json!({
        "clientName": "WEB_REMIX",
        "clientVersion": format!("1.{}.01.00", chrono::Utc::now().format("%Y%m%d")),
        "hl": language.code(),
    });
    if let Some(visitor) = visitor {
        client["visitorData"] = visitor.into();
    }
    json!({ "context": { "client": client } })
}

/// Asks YouTube Music in a language. The crate always sends its own context, without `hl`.
pub struct Browser(reqwest::Client);

impl Browser {
    pub fn new() -> Result<Self> {
        reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(15))
            .user_agent(ytmusicapi::constants::USER_AGENT)
            .build()
            .map(Self)
            .map_err(|e| AppError::new(Code::Internal, e.to_string()))
    }

    async fn ask(&self, body: Value) -> Result<Value> {
        let network = |e: reqwest::Error| AppError::new(Code::Network, e.to_string());
        let answer = self
            .0
            .post("https://music.youtube.com/youtubei/v1/browse?alt=json")
            .header("origin", "https://music.youtube.com")
            .header("cookie", "SOCS=CAI")
            .json(&body)
            .send()
            .await
            .and_then(reqwest::Response::error_for_status)
            .map_err(network)?;
        answer.json().await.map_err(network)
    }

    /// A country's own Charts.
    pub async fn charts(&self, country: &str, language: Language) -> Result<Vec<Value>> {
        let mut body = request(language, None);
        body["browseId"] = Page::Charts.id().into();
        body["formData"] = json!({ "selectedValues": [country] });
        charts(self.ask(body).await?)
    }

    /// `country` picks whose Charts are asked for; empty follows the address of the network.
    /// Where YouTube Music has none for it, those of the world come.
    pub async fn shelves(
        &self,
        page: Page,
        language: Language,
        country: &str,
    ) -> Result<Vec<Value>> {
        let mut first = request(language, None);
        first["browseId"] = page.id().into();
        if page == Page::Charts && !country.is_empty() {
            first["formData"] = json!({ "selectedValues": [country] });
        }
        let raw = self.ask(first).await?;
        let visitor = raw
            .pointer("/responseContext/visitorData")
            .and_then(Value::as_str)
            .map(String::from);
        let (mut shelves, mut next) = read(raw)?;
        for _ in 0..MORE_PAGES {
            let Some(token) = next else { break };
            let mut more = request(language, visitor.as_deref());
            more["continuation"] = token.into();
            // What came first is worth showing without the rest.
            match self.ask(more).await.and_then(read) {
                Ok((mut found, after)) => {
                    shelves.append(&mut found);
                    next = after;
                }
                Err(e) => {
                    tracing::warn!("more of {}: {e}", page.id());
                    break;
                }
            }
        }
        Ok(shelves)
    }
}

/// The name of the Charts of the whole world, which come where a country has none.
const WORLD: &str = "ZZ";

/// The country chosen in the menu of the Charts.
fn chosen(raw: &Value) -> Option<&str> {
    let choices = raw.pointer("/frameworkUpdates/entityBatchUpdate/mutations")?;
    choices.as_array()?.iter().find_map(|change| {
        let choice = change.pointer("/payload/musicFormBooleanChoice")?;
        (choice["selected"] == true).then(|| choice["opaqueToken"].as_str())?
    })
}

/// The shelves of a country's own Charts; none where those of the world came instead.
pub fn charts(raw: Value) -> Result<Vec<Value>> {
    if chosen(&raw) == Some(WORLD) {
        return Ok(Vec::new());
    }
    Ok(read(raw)?.0)
}

/// Copies each `pageType` to where the crate's parser reads it.
fn lift_page_types(value: &mut Value) {
    match value {
        Value::Object(map) => {
            if let Some(endpoint) = map.get_mut("browseEndpoint") {
                let page_type = page_type(endpoint).cloned();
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

fn page_type(browse: &Value) -> Option<&Value> {
    browse
        .pointer("/browseEndpointContextSupportedConfigs/browseEndpointContextMusicConfig/pageType")
}

/// The shelves of one raw answer, and the token of the page after it.
pub fn read(mut raw: Value) -> Result<(Vec<Value>, Option<String>)> {
    lift_page_types(&mut raw);
    let list = raw
        .pointer("/contents/singleColumnBrowseResultsRenderer/tabs/0/tabRenderer/content/sectionListRenderer")
        .or_else(|| raw.pointer("/continuationContents/sectionListContinuation"))
        .ok_or_else(|| AppError::new(Code::Parse, "Unexpected Home response"))?;
    let shelves = list
        .get("contents")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .flat_map(|section| {
            let mut shelves = parse_mixed_content(&vec![section.clone()]);
            let linked = linked_rows(section);
            for shelf in &mut shelves {
                if !linked.is_empty() {
                    shelf["contents"] = linked.clone().into();
                }
                shelf
                    .get_mut("contents")
                    .and_then(Value::as_array_mut)
                    .into_iter()
                    .flatten()
                    .for_each(drop_views);
            }
            shelves
        })
        .collect();
    let next = list
        .pointer("/continuations/0/nextContinuationData/continuation")
        .and_then(Value::as_str)
        .map(String::from);
    Ok((shelves, next))
}

/// The rows of a chart that open an album or an artist; the crate takes them for songs.
fn linked_rows(section: &Value) -> Vec<Value> {
    let rows = section
        .pointer("/musicCarouselShelfRenderer/contents")
        .and_then(Value::as_array);
    rows.into_iter().flatten().filter_map(linked_row).collect()
}

fn linked_row(row: &Value) -> Option<Value> {
    let row = row.get("musicResponsiveListItemRenderer")?;
    let browse = row.pointer("/navigationEndpoint/browseEndpoint")?;
    let kind = page_type(browse)?.as_str()?;
    if !matches!(kind, "MUSIC_PAGE_TYPE_ALBUM" | "MUSIC_PAGE_TYPE_ARTIST") {
        return None;
    }
    let runs = |column: usize| {
        let at =
            format!("/flexColumns/{column}/musicResponsiveListItemFlexColumnRenderer/text/runs");
        row.pointer(&at)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
    };
    let text = |run: &Value| run.get("text").and_then(Value::as_str).map(String::from);
    let title = runs(0).filter_map(text).collect::<String>();
    let mut item = json!({
        "title": title,
        "browseId": browse.get("browseId"),
        "thumbnails": row.pointer("/thumbnail/musicThumbnailRenderer/thumbnail/thumbnails"),
    });
    if kind == "MUSIC_PAGE_TYPE_ALBUM" {
        let year = |t: &String| t.len() == 4 && t.bytes().all(|b| b.is_ascii_digit());
        item["year"] = runs(1).filter_map(text).rfind(year).into();
        // Artists without a page of their own have no link.
        let named = |run: &&Value| {
            text(run).is_some_and(|t| !year(&t) && t.chars().any(char::is_alphanumeric))
        };
        item["artists"] = runs(1)
            .step_by(2)
            .filter(named)
            .map(|run| {
                let id = run.pointer("/navigationEndpoint/browseEndpoint/browseId");
                json!({ "name": run.get("text"), "id": id })
            })
            .collect();
    }
    Some(item)
}

/// "10 Tr lượt xem" is the views of a video; the crate knows them only in English.
fn drop_views(item: &mut Value) {
    if let Some(artists) = item.get_mut("artists").and_then(Value::as_array_mut) {
        artists.retain(|artist| {
            let name = artist
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let counted = name.starts_with(|c: char| c.is_ascii_digit()) && name.contains(" lượt ");
            !(counted && artist.get("id").is_none_or(Value::is_null))
        });
    }
}

/// A channel's name and picture from any header, and its shelves as the crate names them.
pub fn channel(mut raw: Value) -> Value {
    let at = |pointer: &str| raw.pointer(pointer).cloned().unwrap_or(Value::Null);
    let first = |pointers: [&str; 3]| {
        pointers
            .into_iter()
            .map(at)
            .find(|v| !v.is_null())
            .unwrap_or(Value::Null)
    };
    let title = first([
        "/header/musicVisualHeaderRenderer/title/runs/0/text",
        "/header/musicImmersiveHeaderRenderer/title/runs/0/text",
        "/header/musicHeaderRenderer/title/runs/0/text",
    ]);
    // The first is the picture of the channel, the others what is behind it.
    let thumbnails = first([
        "/header/musicVisualHeaderRenderer/foregroundThumbnail/musicThumbnailRenderer/thumbnail/thumbnails",
        "/header/musicVisualHeaderRenderer/thumbnail/musicThumbnailRenderer/thumbnail/thumbnails",
        "/header/musicImmersiveHeaderRenderer/thumbnail/musicThumbnailRenderer/thumbnail/thumbnails",
    ]);
    let mut sections = raw
        .pointer_mut(
            "/contents/singleColumnBrowseResultsRenderer/tabs/0/tabRenderer/content/sectionListRenderer/contents",
        )
        .and_then(Value::as_array_mut)
        .map(std::mem::take)
        .unwrap_or_default();
    for section in &mut sections {
        let title = section.pointer_mut(
            "/musicCarouselShelfRenderer/header/musicCarouselShelfBasicHeaderRenderer/title/runs/0/text",
        );
        let Some(title) = title else { continue };
        let known = match title.as_str().unwrap_or_default().to_lowercase() {
            t if t.starts_with("playlists by ") => "Playlists",
            t if t == "fans might also like" => "Related",
            _ => continue,
        };
        *title = known.into();
    }
    let mut channel = Value::Object(parse_channel_contents(&sections));
    channel["title"] = title;
    channel["thumbnails"] = thumbnails;
    channel
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_playlist_cards_and_the_next_page() {
        let raw = json!({ "continuationContents": { "sectionListContinuation": {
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
        let (shelves, next) = read(raw).unwrap();
        assert_eq!(shelves[0]["contents"][0]["playlistId"], "PL123");
        assert_eq!(next.as_deref(), Some("next"));
    }

    #[test]
    fn a_country_without_charts_of_its_own_has_none() {
        let raw = |code: &str| {
            json!({
                "contents": { "singleColumnBrowseResultsRenderer": { "tabs": [{ "tabRenderer": {
                    "content": { "sectionListRenderer": { "contents": [{ "musicCarouselShelfRenderer": {
                        "header": { "musicCarouselShelfBasicHeaderRenderer": {
                            "title": { "runs": [{ "text": "Video charts" }] } } },
                        "contents": [] } }] } } } }] } },
                "frameworkUpdates": { "entityBatchUpdate": { "mutations": [
                    { "payload": {} },
                    { "payload": { "musicFormBooleanChoice": { "selected": false, "opaqueToken": "ZZ" } } },
                    { "payload": { "musicFormBooleanChoice": { "selected": true, "opaqueToken": code } } },
                ] } },
            })
        };
        assert_eq!(charts(raw("VN")).unwrap().len(), 1);
        assert!(charts(raw("ZZ")).unwrap().is_empty());
    }

    #[test]
    fn an_answer_without_a_list_is_an_error() {
        assert_eq!(read(json!({})).unwrap_err().code, Code::Parse);
    }
}
