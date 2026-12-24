//! Sends the user's own synced lyrics to LRCLIB. Publishing is anonymous and public; it
//! asks for a small proof of work first. Only ever done when the user says so.

use ring::digest::{digest, SHA256};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::error::{AppError, Code, Result};
use crate::library::StoredLyrics;
use crate::lyrics::parse_lrc;
use crate::model::Track;

/// Far more than the usual challenge takes; past it something is wrong.
const MOST_TRIES: u64 = 500_000_000;

/// The number that, after `prefix`, hashes to no more than `target`.
fn solve(prefix: &str, target: &[u8], tries: u64) -> Option<u64> {
    (0..tries)
        .find(|nonce| digest(&SHA256, format!("{prefix}{nonce}").as_bytes()).as_ref() <= target)
}

fn bytes(hex: &str) -> Option<Vec<u8>> {
    if hex.len() != 64 || !hex.is_ascii() {
        return None;
    }
    (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).ok())
        .collect()
}

fn timed(ms: i64, text: &str) -> String {
    let ms = ms.max(0);
    format!(
        "[{:02}:{:02}.{:02}] {text}",
        ms / 60_000,
        ms / 1000 % 60,
        ms / 10 % 100
    )
}

/// What LRCLIB is sent, with the user's nudge of the timing worked into the lines.
fn body(track: &Track, stored: &StoredLyrics) -> Result<Value> {
    let invalid = |message: &str| AppError::new(Code::InvalidInput, message);
    let lines = parse_lrc(stored.synced.as_deref().unwrap_or_default());
    if lines.is_empty() {
        return Err(invalid("There are no synced lyrics to publish"));
    }
    if stored.credit.is_some() {
        return Err(invalid("These lyrics belong to somebody else"));
    }
    let artist = track.artists.join(", ");
    if track.title.is_empty() || artist.is_empty() || !(1..=3600).contains(&track.duration_sec) {
        return Err(invalid(
            "The title, Artist or length of this Track is missing",
        ));
    }
    let synced: Vec<_> = lines
        .iter()
        .map(|l| timed(l.time_ms + stored.offset_ms, &l.text))
        .collect();
    let plain: Vec<_> = lines.iter().map(|l| l.text.as_str()).collect();
    Ok(json!({
        "trackName": track.title,
        "artistName": artist,
        // A single is filed under its own name.
        "albumName": track.album.as_ref().map_or(&track.title, |a| &a.title),
        "duration": track.duration_sec,
        "plainLyrics": plain.join("\n"),
        "syncedLyrics": synced.join("\n"),
    }))
}

#[derive(Deserialize)]
struct Challenge {
    prefix: String,
    target: String,
}

pub async fn publish(client: &reqwest::Client, track: &Track, stored: &StoredLyrics) -> Result<()> {
    let body = body(track, stored)?;
    let network = |e: reqwest::Error| AppError::new(Code::Network, e.to_string());
    let agent = concat!(
        "Kumo/",
        env!("CARGO_PKG_VERSION"),
        " (https://github.com/thuo-huynh/kumo)"
    );
    let challenge: Challenge = client
        .post("https://lrclib.net/api/request-challenge")
        .header("User-Agent", agent)
        .send()
        .await
        .map_err(network)?
        .error_for_status()
        .map_err(network)?
        .json()
        .await
        .map_err(|e| AppError::new(Code::Parse, e.to_string()))?;
    let target = bytes(&challenge.target)
        .ok_or_else(|| AppError::new(Code::Parse, "LRCLIB sent an odd challenge"))?;
    let prefix = challenge.prefix.clone();
    let nonce = tauri::async_runtime::spawn_blocking(move || solve(&prefix, &target, MOST_TRIES))
        .await
        .map_err(|e| AppError::new(Code::Internal, e.to_string()))?
        .ok_or_else(|| AppError::new(Code::Internal, "The proof of work took too long"))?;
    client
        .post("https://lrclib.net/api/publish")
        .header("User-Agent", agent)
        .header("X-Publish-Token", format!("{}:{nonce}", challenge.prefix))
        .json(&body)
        .send()
        .await
        .map_err(network)?
        .error_for_status()
        .map_err(network)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::tests::track;

    #[test]
    fn the_nonce_found_meets_the_target() {
        let target = bytes(&format!("00{}", "f".repeat(62))).unwrap();
        let nonce = solve("abc", &target, 100_000).unwrap();
        let hash = digest(&SHA256, format!("abc{nonce}").as_bytes());
        assert_eq!(hash.as_ref()[0], 0);
        assert!(solve("abc", &[0; 32], 100).is_none());
        assert!(bytes("zz").is_none() && bytes(&"é".repeat(32)).is_none());
    }

    #[test]
    fn the_body_carries_the_nudged_times() {
        let stored = StoredLyrics {
            synced: Some("[00:01.00] one\n[01:02.50] two".into()),
            offset_ms: -500,
            ..Default::default()
        };
        let sent = body(&track("a", "Ai"), &stored).unwrap();
        assert_eq!(sent["syncedLyrics"], "[00:00.50] one\n[01:02.00] two");
        assert_eq!(sent["plainLyrics"], "one\ntwo");
        assert_eq!(sent["albumName"], sent["trackName"]);
        assert!(body(&track("a", "Ai"), &StoredLyrics::default()).is_err());
        let theirs = StoredLyrics {
            credit: Some("Musixmatch".into()),
            ..stored
        };
        assert!(body(&track("a", "Ai"), &theirs).is_err());
    }
}
