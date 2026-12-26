//! The real signed-in requests. Redirects are not followed and only https is spoken, so the
//! cookies reach music.youtube.com, and for a listen the address `playback_report` allows.

use std::sync::Arc;
use std::time::{Duration, Instant};

use async_trait::async_trait;
use innertube_rs::endpoints::player::resolve_stream_url;
use innertube_rs::{Innertube, Player};
use reqwest::header::{HeaderMap, HeaderValue, AUTHORIZATION, COOKIE, ORIGIN as ORIGIN_HEADER};
use serde_json::{json, Value};

use super::{pick_format, playback_report, solved, unix_now, Cookies, Miss, Source, ORIGIN};
use crate::remote::random;
use crate::stream::StreamInfo;

const PLAYER_URL: &str = "https://music.youtube.com/youtubei/v1/player?prettyPrint=false";
const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Safari/537.36";
/// YouTube changes its player script every few days.
const PLAYER_TTL: Duration = Duration::from_secs(6 * 60 * 60);

#[derive(Default)]
pub struct Live {
    /// The player script that solves the ciphered URLs, fetched without the cookies.
    player: tokio::sync::Mutex<Option<(Instant, Arc<Player>)>>,
}

fn client() -> std::result::Result<reqwest::Client, Miss> {
    reqwest::Client::builder()
        .https_only(true)
        .redirect(reqwest::redirect::Policy::none())
        // YouTube's header block is larger than the default limit (see innertube-rs).
        .http2_max_header_list_size(256 * 1024)
        .user_agent(USER_AGENT)
        .timeout(Duration::from_secs(15))
        .build()
        .map_err(|_| Miss::Failed)
}

fn headers(cookies: &Cookies, now: u64) -> std::result::Result<HeaderMap, Miss> {
    let secret = |text: String| {
        let mut value = HeaderValue::from_str(&text).map_err(|_| Miss::Failed)?;
        value.set_sensitive(true);
        Ok::<_, Miss>(value)
    };
    let mut headers = HeaderMap::new();
    headers.insert(COOKIE, secret(cookies.header())?);
    headers.insert(AUTHORIZATION, secret(cookies.authorization(now))?);
    headers.insert(ORIGIN_HEADER, HeaderValue::from_static(ORIGIN));
    headers.insert("X-Origin", HeaderValue::from_static(ORIGIN));
    headers.insert("X-Goog-AuthUser", HeaderValue::from_static("0"));
    Ok(headers)
}

/// `date` is `YYYYMMDD`: the web player's version is named for the day it shipped.
fn body(video_id: &str, signature_timestamp: u32, date: &str) -> Value {
    json!({
        "context": { "client": {
            "clientName": "WEB_REMIX",
            "clientVersion": format!("1.{date}.01.00"),
            "hl": "en",
        } },
        "videoId": video_id,
        "contentCheckOk": true,
        "racyCheckOk": true,
        "playbackContext": { "contentPlaybackContext": {
            "signatureTimestamp": signature_timestamp,
        } },
    })
}

async fn ask_player(
    http: &reqwest::Client,
    cookies: &Cookies,
    video_id: &str,
    signature_timestamp: u32,
) -> std::result::Result<Value, Miss> {
    let date = chrono::Utc::now().format("%Y%m%d").to_string();
    let response = http
        .post(PLAYER_URL)
        .headers(headers(cookies, unix_now())?)
        .json(&body(video_id, signature_timestamp, &date))
        .send()
        .await
        .map_err(|_| Miss::Failed)?;
    taken(&response)?;
    response.json().await.map_err(|_| Miss::Failed)
}

fn taken(response: &reqwest::Response) -> std::result::Result<(), Miss> {
    match response.status().as_u16() {
        200 | 204 => Ok(()),
        401 | 403 => Err(Miss::Refused),
        _ => Err(Miss::Failed),
    }
}

/// What YouTube's web player calls one playback: 16 characters picked at random.
fn playback_id() -> std::result::Result<String, Miss> {
    const LETTERS: &[u8; 64] = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789-_";
    let bytes = random::<16>().map_err(|_| Miss::Failed)?;
    Ok(bytes
        .iter()
        .map(|b| char::from(LETTERS[usize::from(b % 64)]))
        .collect())
}

async fn report(cookies: &Cookies, video_id: &str) -> std::result::Result<(), Miss> {
    let http = client()?;
    // Only the address to report to is wanted here, so any recent player version will do.
    let yesterday = u32::try_from(unix_now() / 86_400).unwrap_or(1) - 1;
    let answer = ask_player(&http, cookies, video_id, yesterday).await?;
    let mut url = playback_report(&answer)?;
    url.query_pairs_mut()
        .append_pair("ver", "2")
        .append_pair("c", "WEB_REMIX")
        .append_pair("cpn", &playback_id()?);
    let response = http
        .get(url)
        .headers(headers(cookies, unix_now())?)
        .send()
        .await
        .map_err(|_| Miss::Failed)?;
    taken(&response)
}

impl Live {
    async fn player(&self) -> std::result::Result<Arc<Player>, Miss> {
        let mut slot = self.player.lock().await;
        if let Some((at, player)) = &*slot {
            if at.elapsed() < PLAYER_TTL {
                return Ok(player.clone());
            }
        }
        // An anonymous client of its own: only its player is used.
        let player = Innertube::new()
            .await
            .map_err(|e| {
                tracing::warn!("player script not usable: {e}");
                Miss::Failed
            })?
            .player;
        *slot = Some((Instant::now(), player.clone()));
        Ok(player)
    }

    async fn ask(
        &self,
        cookies: &Cookies,
        video_id: &str,
    ) -> std::result::Result<StreamInfo, Miss> {
        let http = client()?;
        let player = self.player().await?;
        let stamp = player.decipherer.signature_timestamp;
        let answer = ask_player(&http, cookies, video_id, stamp).await?;
        let format = pick_format(&answer)?;
        let raw = format.get_raw_cipher_url().map(|(url, _, _)| url);
        let raw = raw.or_else(|| format.url.clone()).ok_or(Miss::Failed)?;
        let raw_n = url::Url::parse(&raw).ok().and_then(|u| {
            u.query_pairs()
                .find(|(k, _)| k == "n")
                .map(|(_, v)| v.into_owned())
        });
        let url = resolve_stream_url(&format, &player.decipherer).map_err(|e| {
            tracing::warn!(video_id, "256 kbps URL not deciphered: {e}");
            Miss::Failed
        })?;
        if !solved(&url, raw_n.as_deref()) {
            tracing::warn!(video_id, "256 kbps URL not deciphered");
            return Err(Miss::Failed);
        }
        // What the audio element asks first, without cookies; the body is not read.
        let check = http
            .get(&url)
            .header("Range", "bytes=0-")
            .send()
            .await
            .map_err(|_| Miss::Failed)?;
        if !check.status().is_success() {
            tracing::warn!(video_id, status = %check.status(), "256 kbps URL refused");
            // Perhaps an outdated player script: fetch it again next time.
            *self.player.lock().await = None;
            return Err(Miss::Failed);
        }
        Ok(StreamInfo {
            url,
            mime_type: format.mime_type,
            bitrate: Some(format.bitrate),
            max: None,
        })
    }
}

#[async_trait]
impl Source for Live {
    async fn premium(
        &self,
        cookies: &Cookies,
        video_id: &str,
    ) -> std::result::Result<StreamInfo, Miss> {
        // The usual stream is waiting behind this one, so it does not get long.
        tokio::time::timeout(Duration::from_secs(20), self.ask(cookies, video_id))
            .await
            .unwrap_or(Err(Miss::Failed))
    }

    async fn listened(&self, cookies: &Cookies, video_id: &str) -> std::result::Result<(), Miss> {
        report(cookies, video_id).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_request_carries_the_session_as_secrets() {
        let cookies = Cookies::from_jar([
            ("SAPISID", "sapi", ".youtube.com"),
            ("SID", "sid", ".youtube.com"),
        ])
        .unwrap();
        let headers = headers(&cookies, 1_700_000_000).unwrap();
        assert_eq!(headers[COOKIE], "SAPISID=sapi; SID=sid");
        assert!(headers[COOKIE].is_sensitive() && headers[AUTHORIZATION].is_sensitive());
        assert!(!format!("{headers:?}").contains("sapi;"));
        assert!(PLAYER_URL.starts_with("https://music.youtube.com/"));
        let body = body("abc", 20802, "20261222");
        assert_eq!(
            body["context"]["client"]["clientVersion"],
            "1.20261222.01.00"
        );
        assert_eq!(
            body["playbackContext"]["contentPlaybackContext"]["signatureTimestamp"],
            20802
        );
    }
}
