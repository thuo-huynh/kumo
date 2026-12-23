//! Releases with a date still to come, from MusicBrainz.

use std::time::Duration;

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

use crate::error::{AppError, Code, Result};

/// MusicBrainz asks for a name, a version and a way to reach the author.
const USER_AGENT: &str = concat!(
    "Kumo/",
    env!("CARGO_PKG_VERSION"),
    " ( https://github.com/thuo-huynh/kumo )"
);
/// When MusicBrainz is busy it refuses most requests at random, so it takes several.
const ATTEMPTS: u32 = 8;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Upcoming {
    pub artist: String,
    pub title: String,
    /// `YYYY-MM-DD`.
    pub date: String,
}

#[derive(Deserialize)]
struct Response {
    #[serde(rename = "release-groups", default)]
    groups: Vec<Group>,
}

#[derive(Deserialize)]
struct Group {
    title: String,
    #[serde(rename = "first-release-date", default)]
    date: String,
    #[serde(rename = "artist-credit", default)]
    credit: Vec<Credit>,
}

#[derive(Deserialize)]
struct Credit {
    name: String,
}

/// Those by exactly this artist, from `today` on. A date without a day is left out,
/// as there is nothing to count down to.
pub fn parse(json: &[u8], artist: &str, today: NaiveDate) -> Result<Vec<Upcoming>> {
    let response: Response =
        serde_json::from_slice(json).map_err(|e| AppError::new(Code::Parse, e.to_string()))?;
    let wanted = artist.to_lowercase();
    Ok(response
        .groups
        .into_iter()
        .filter(|g| g.credit.iter().any(|c| c.name.to_lowercase() == wanted))
        .filter(|g| NaiveDate::parse_from_str(&g.date, "%Y-%m-%d").is_ok_and(|date| date >= today))
        .map(|g| Upcoming {
            artist: artist.to_string(),
            title: g.title,
            date: g.date,
        })
        .collect())
}

/// Sends the artist's name to MusicBrainz, which allows one request a second.
pub async fn fetch(client: &reqwest::Client, artist: &str) -> Result<Vec<Upcoming>> {
    let today = chrono::Local::now().date_naive();
    let name = artist.replace(['\\', '"'], " ");
    let mut url = url::Url::parse("https://musicbrainz.org/ws/2/release-group/").expect("constant");
    url.query_pairs_mut()
        .append_pair(
            "query",
            &format!("artist:\"{name}\" AND firstreleasedate:[{today} TO *]"),
        )
        .append_pair("fmt", "json")
        .append_pair("limit", "25");
    let network = |e: reqwest::Error| AppError::new(Code::Network, e.to_string());
    // MusicBrainz answers 503 when it is busy or asked too often, so that is asked again.
    let mut attempt = 1;
    let response = loop {
        let response = client
            .get(url.as_str())
            .header("User-Agent", USER_AGENT)
            .send()
            .await
            .map_err(network)?;
        if response.status() != reqwest::StatusCode::SERVICE_UNAVAILABLE || attempt == ATTEMPTS {
            break response.error_for_status().map_err(network)?;
        }
        tokio::time::sleep(Duration::from_millis(1100)).await;
        attempt += 1;
    };
    parse(&response.bytes().await.map_err(network)?, artist, today)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_dated_future_releases_of_that_artist() {
        let json = br#"{"release-groups":[
            {"title":"Next","first-release-date":"2027-02-01","artist-credit":[{"name":"Ann"}]},
            {"title":"Old","first-release-date":"2020-01-01","artist-credit":[{"name":"Ann"}]},
            {"title":"Someday","first-release-date":"2027","artist-credit":[{"name":"Ann"}]},
            {"title":"Other","first-release-date":"2027-03-01","artist-credit":[{"name":"Ann B"}]}]}"#;
        let today = NaiveDate::from_ymd_opt(2026, 12, 22).unwrap();
        let found = parse(json, "ann", today).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(
            (found[0].title.as_str(), found[0].date.as_str()),
            ("Next", "2027-02-01")
        );
    }
}
