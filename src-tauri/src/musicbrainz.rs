//! Asking MusicBrainz, which allows one request a second and is often busy.

use std::time::Duration;

use reqwest::StatusCode;

use crate::error::{AppError, Code, Result};

/// MusicBrainz asks for a name, a version and a way to reach the author.
const USER_AGENT: &str = concat!(
    "Kumo/",
    env!("CARGO_PKG_VERSION"),
    " ( https://github.com/thuo-huynh/kumo )"
);
/// When MusicBrainz is busy it refuses most requests at random, so it takes several.
const ATTEMPTS: u32 = 8;
/// What it asks for between two requests.
pub const PAUSE: Duration = Duration::from_millis(1100);

/// `path` is what follows `/ws/2/`.
pub fn address(path: &str, query: &[(&str, &str)]) -> url::Url {
    let mut url = url::Url::parse("https://musicbrainz.org/ws/2/")
        .and_then(|base| base.join(path))
        .expect("a path of ours");
    url.query_pairs_mut()
        .extend_pairs(query)
        .append_pair("fmt", "json");
    url
}

/// Text inside the quotes of a search.
pub fn quoted(text: &str) -> String {
    format!("\"{}\"", text.replace(['\\', '"'], " "))
}

pub async fn get(client: &reqwest::Client, url: &url::Url) -> Result<Vec<u8>> {
    let network = |e: reqwest::Error| AppError::new(Code::Network, e.to_string());
    // It answers 503 when it is busy or asked too often, so that is asked again.
    let mut attempt = 1;
    let response = loop {
        let response = client
            .get(url.as_str())
            .header("User-Agent", USER_AGENT)
            .send()
            .await
            .map_err(network)?;
        if response.status() != StatusCode::SERVICE_UNAVAILABLE || attempt == ATTEMPTS {
            break response.error_for_status().map_err(network)?;
        }
        tokio::time::sleep(PAUSE).await;
        attempt += 1;
    };
    Ok(response.bytes().await.map_err(network)?.to_vec())
}
