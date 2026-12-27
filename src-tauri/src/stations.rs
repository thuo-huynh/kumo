//! Stations: live radio of the internet, found in the directory of radio-browser.info.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::Duration;

use reqwest::Client;
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::{AppError, Code, Result};
use crate::library::{now, LibraryRepo};
use crate::spoken::web;

/// Schema step: favourite Stations.
pub const SCHEMA: &str = "
    CREATE TABLE stations (
        id TEXT PRIMARY KEY, station_json TEXT NOT NULL, cover TEXT, saved_at INTEGER NOT NULL);";

/// The directory runs on several servers with the same data; the next one is asked when
/// one does not answer.
const SERVERS: [&str; 2] = [
    "https://de1.api.radio-browser.info",
    "https://fi1.api.radio-browser.info",
];
/// Asked for at once; those with HLS then go.
const PAGE: u32 = 100;
const PREFIX: &str = "radio:";

/// Tells the frontend that this never ends and is for the WebView alone.
pub const LIVE: &str = "#live";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Station {
    pub id: String,
    pub name: String,
    pub url: String,
    pub country: String,
    pub tags: Vec<String>,
    pub codec: String,
    pub bitrate: u32,
    pub cover_url: Option<String>,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Country {
    pub code: String,
    pub name: String,
}

fn is_web(address: &str) -> bool {
    url::Url::parse(address).is_ok_and(|u| matches!(u.scheme(), "http" | "https"))
}

fn station(value: &Value) -> Option<Station> {
    let text = |name: &str| value[name].as_str().unwrap_or_default().trim().to_string();
    let url = [text("url_resolved"), text("url")]
        .into_iter()
        .find(|u| is_web(u))?;
    let (uuid, name) = (text("stationuuid"), text("name"));
    if uuid.is_empty() || name.is_empty() {
        return None;
    }
    Some(Station {
        id: format!("{PREFIX}{uuid}"),
        name,
        url,
        country: text("countrycode"),
        tags: text("tags")
            .split(',')
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .take(3)
            .map(str::to_string)
            .collect(),
        codec: text("codec"),
        bitrate: value["bitrate"]
            .as_u64()
            .and_then(|n| n.try_into().ok())
            .unwrap_or(0),
        cover_url: Some(text("favicon")).filter(|u| is_web(u)),
    })
}

fn list(json: &str) -> Result<Vec<Value>> {
    serde_json::from_str(json).map_err(|e| AppError::new(Code::Parse, e.to_string()))
}

async fn ask(client: &Client, path: &str) -> Result<String> {
    let mut failed = None;
    for server in SERVERS {
        match web::text(client, &format!("{server}/json/{path}")).await {
            Ok(answer) => return Ok(answer),
            Err(e) if e.code == Code::Network => failed = Some(e),
            Err(e) => return Err(e),
        }
    }
    Err(failed.unwrap_or_else(|| AppError::new(Code::Network, "No directory server")))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Order {
    /// Tuned in to by the most in the last day.
    Clicks,
    /// Liked by the most.
    Votes,
}

/// The first in `order` come first. HLS is left out: WebView2 cannot play it.
fn search_path(name: &str, tag: &str, country: &str, order: Order, page: u32) -> String {
    let order = match order {
        Order::Clicks => "clickcount",
        Order::Votes => "votes",
    };
    let query = url::form_urlencoded::Serializer::new(String::new())
        .append_pair("name", name)
        .append_pair("tag", tag)
        .append_pair("countrycode", country)
        .append_pair("hidebroken", "true")
        .append_pair("order", order)
        .append_pair("reverse", "true")
        .append_pair("limit", &PAGE.to_string())
        .append_pair("offset", &(page * PAGE).to_string())
        .finish();
    format!("stations/search?{query}")
}

pub async fn search(
    client: &Client,
    name: &str,
    tag: &str,
    country: &str,
    order: Order,
    page: u32,
) -> Result<Vec<Station>> {
    let found = list(&ask(client, &search_path(name, tag, country, order, page)).await?)?;
    Ok(found
        .iter()
        .filter(|s| s["hls"] != 1)
        .filter_map(station)
        .collect())
}

pub async fn countries(client: &Client) -> Result<Vec<Country>> {
    let path = "countries?hidebroken=true&order=stationcount&reverse=true";
    Ok(list(&ask(client, path).await?)?
        .iter()
        .filter_map(|c| {
            let text = |name: &str| c[name].as_str().filter(|t| !t.is_empty());
            Some(Country {
                code: text("iso_3166_1")?.to_string(),
                name: text("name")?.to_string(),
            })
        })
        .collect())
}

/// The Station as the directory has it now, by its id.
pub async fn look_up(client: &Client, id: &str) -> Result<Station> {
    let none = || AppError::new(Code::NotFound, "The directory does not have this station");
    let uuid = id.strip_prefix(PREFIX).ok_or_else(none)?;
    if !uuid.chars().all(|c| c.is_ascii_hexdigit() || c == '-') {
        return Err(none());
    }
    let answer = ask(client, &format!("stations/byuuid/{uuid}")).await?;
    list(&answer)?.iter().find_map(station).ok_or_else(none)
}

/// The directory asks apps to count each time a Station is played.
pub async fn count(client: &Client, id: &str) {
    if let Some(uuid) = id.strip_prefix(PREFIX) {
        let _ = ask(client, &format!("url/{uuid}")).await;
    }
}

/// Where the Station playing now is, for asking what is on air.
#[derive(Default)]
pub struct Tuned(Mutex<Option<(String, String)>>, AtomicU64);

impl Tuned {
    pub fn set(&self, id: &str, url: &str) {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = Some((id.into(), url.into()));
    }

    /// The address of the last one.
    pub fn last(&self) -> Option<String> {
        let tuned = self.0.lock().unwrap_or_else(|e| e.into_inner());
        tuned.as_ref().map(|(_, url)| url.clone())
    }

    /// A number for a new listener; the one before is no longer listening.
    pub fn listen(&self) -> u64 {
        self.1.fetch_add(1, Ordering::SeqCst) + 1
    }

    pub fn is_listening(&self, listener: u64) -> bool {
        self.1.load(Ordering::SeqCst) == listener
    }

    pub fn url(&self, id: &str) -> Option<String> {
        let tuned = self.0.lock().unwrap_or_else(|e| e.into_inner());
        tuned
            .as_ref()
            .filter(|(t, _)| t == id)
            .map(|(_, u)| u.clone())
    }
}

/// Audio between two notes of the song; servers send 8 or 16 KB.
const MOST_AUDIO: usize = 256 * 1024;
const PATIENCE: Duration = Duration::from_secs(15);

/// The song a Station says is on the air: it stands between pieces of its audio, when asked
/// for (the "ICY" way of SHOUTcast and Icecast). `None` where the Station sends none.
pub async fn on_air(client: &Client, url: &str) -> Result<Option<String>> {
    let network = |e: reqwest::Error| AppError::new(Code::Network, e.without_url().to_string());
    let mut response = client
        .get(url)
        .header("Icy-MetaData", "1")
        .send()
        .await
        .map_err(network)?;
    let every: Option<usize> = response
        .headers()
        .get("icy-metaint")
        .and_then(|v| v.to_str().ok()?.trim().parse().ok());
    let Some(every) = every.filter(|n| (1..=MOST_AUDIO).contains(n)) else {
        return Ok(None);
    };
    let read = async {
        let mut bytes = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(network)? {
            bytes.extend_from_slice(&chunk);
            if let Some(note) = note(&bytes, every) {
                return Ok(title(note));
            }
        }
        Ok(None)
    };
    tokio::time::timeout(PATIENCE, read)
        .await
        .unwrap_or(Ok(None))
}

/// The first note, once all of it is there: a byte with its length in sixteens, then text.
fn note(bytes: &[u8], every: usize) -> Option<&[u8]> {
    let len = usize::from(*bytes.get(every)?) * 16;
    bytes.get(every + 1..every + 1 + len)
}

fn title(note: &[u8]) -> Option<String> {
    // Old servers write Latin-1.
    let text = std::str::from_utf8(note)
        .map(str::to_string)
        .unwrap_or_else(|_| note.iter().map(|b| char::from(*b)).collect());
    let rest = text.split_once("StreamTitle='")?.1;
    let title = rest.split_once("';").map_or(rest, |(title, _)| title);
    let title = title.trim_matches(|c: char| c == '\0' || c == '-' || c.is_whitespace());
    (!title.is_empty()).then(|| title.to_string())
}

impl LibraryRepo {
    pub fn stations(&self) -> Result<Vec<Station>> {
        let db = self.db();
        let mut statement =
            db.prepare("SELECT station_json FROM stations ORDER BY saved_at DESC, rowid DESC")?;
        let rows = statement.query_map([], |r| r.get::<_, String>(0))?;
        let mut stations = Vec::new();
        for row in rows {
            stations.extend(serde_json::from_str::<Station>(&row?));
        }
        Ok(stations)
    }

    pub fn station(&self, id: &str) -> Result<Option<Station>> {
        let json: Option<String> = self
            .db()
            .query_row(
                "SELECT station_json FROM stations WHERE id = ?1",
                [id],
                |r| r.get(0),
            )
            .optional()?;
        Ok(json.and_then(|json| serde_json::from_str(&json).ok()))
    }

    pub fn save_station(&self, station: &Station, saved: bool) -> Result<()> {
        if !station.id.starts_with(PREFIX) || !is_web(&station.url) {
            return Err(AppError::new(Code::InvalidInput, "Not a station"));
        }
        if saved {
            let json = serde_json::to_string(station)
                .map_err(|e| AppError::new(Code::Internal, e.to_string()))?;
            self.db().execute(
                "INSERT INTO stations (id, station_json, cover, saved_at) VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT (id) DO UPDATE SET station_json = ?2, cover = ?3",
                params![station.id, json, station.cover_url, now()],
            )?;
        } else {
            self.db()
                .execute("DELETE FROM stations WHERE id = ?1", [&station.id])?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::tests::repo;

    const ANSWER: &str = r#"{"stationuuid":"d28420a4-ecc","name":" Smooth ","url":"http://a.example/x.m3u",
        "url_resolved":"http://b.example/mp3","favicon":"","tags":"jazz,,easy listening,a,b",
        "countrycode":"US","codec":"MP3","bitrate":192,"hls":0}"#;

    #[test]
    fn reads_what_the_directory_says() {
        let found = station(&serde_json::from_str(ANSWER).unwrap()).unwrap();
        assert_eq!(found.id, "radio:d28420a4-ecc");
        assert_eq!((found.name.as_str(), found.bitrate), ("Smooth", 192));
        assert_eq!(found.url, "http://b.example/mp3");
        assert_eq!(found.tags, ["jazz", "easy listening", "a"]);
        assert_eq!(found.cover_url, None);
        let file = serde_json::json!({ "stationuuid": "1", "name": "x", "url": "file:///etc" });
        assert!(station(&file).is_none());
        assert!(search_path("a&b", "", "VN", Order::Votes, 1).contains("name=a%26b"));
        assert!(search_path("", "", "", Order::Clicks, 2).contains("offset=200"));
    }

    #[test]
    fn the_song_on_air_stands_between_the_audio() {
        let mut bytes = vec![7; 32];
        assert_eq!(note(&bytes, 32), None);
        let text = b"StreamTitle='Ana - It's late';StreamUrl='';";
        bytes.push(3);
        bytes.extend_from_slice(text);
        assert_eq!(note(&bytes, 32), None);
        bytes.resize(32 + 1 + 48 + 5, 0);
        assert_eq!(
            title(note(&bytes, 32).unwrap()).as_deref(),
            Some("Ana - It's late")
        );
        assert_eq!(
            title(b"StreamTitle='Caf\xe9';").as_deref(),
            Some("Caf\u{e9}")
        );
        assert_eq!(title(b"StreamTitle=' - ';"), None);
        assert_eq!(title(b""), None);
    }

    #[test]
    fn favourites_are_kept_and_come_back_from_a_backup() {
        let (dir, library) = repo();
        let one = station(&serde_json::from_str(ANSWER).unwrap()).unwrap();
        library.save_station(&one, true).unwrap();
        library.save_station(&one, true).unwrap();
        assert_eq!(library.stations().unwrap(), std::slice::from_ref(&one));
        let copy = dir.path().join("copy.db");
        library.copy_to(&copy).unwrap();
        library.save_station(&one, false).unwrap();
        assert!(library.station(&one.id).unwrap().is_none());
        library.replace_from(&copy).unwrap();
        assert_eq!(library.station(&one.id).unwrap(), Some(one.clone()));
        let bad = Station {
            url: "file:///x".into(),
            ..one
        };
        assert!(library.save_station(&bad, true).is_err());
    }
}
