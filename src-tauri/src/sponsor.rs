//! Non-music segments from SponsorBlock.

use serde::{Deserialize, Serialize};

use crate::error::{AppError, Code, Result};

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Segment {
    pub start: f64,
    pub end: f64,
}

#[derive(Deserialize)]
struct Raw {
    segment: [f64; 2],
}

pub fn parse(json: &[u8]) -> Result<Vec<Segment>> {
    let raw: Vec<Raw> =
        serde_json::from_slice(json).map_err(|e| AppError::new(Code::Parse, e.to_string()))?;
    let mut segments: Vec<Segment> = raw
        .into_iter()
        .map(|r| Segment {
            start: r.segment[0],
            end: r.segment[1],
        })
        .filter(|s| s.start >= 0.0 && s.end > s.start)
        .collect();
    segments.sort_by(|a, b| a.start.total_cmp(&b.start));
    Ok(segments)
}

/// Sends the video id to SponsorBlock, so it is only called when the user turns it on.
pub async fn segments(client: &reqwest::Client, video_id: &str) -> Result<Vec<Segment>> {
    let mut url = url::Url::parse("https://sponsor.ajay.app/api/skipSegments").expect("constant");
    url.query_pairs_mut()
        .append_pair("videoID", video_id)
        .append_pair(
            "categories",
            r#"["sponsor","selfpromo","intro","outro","music_offtopic"]"#,
        );
    let network = |e: reqwest::Error| AppError::new(Code::Network, e.to_string());
    let response = client.get(url.as_str()).send().await.map_err(network)?;
    // 404 means nobody has marked this video.
    if response.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(Vec::new());
    }
    let response = response.error_for_status().map_err(network)?;
    parse(&response.bytes().await.map_err(network)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_sorts_and_drops_empty_segments() {
        let json = br#"[{"segment":[200.5,210],"category":"outro"},
            {"segment":[0,12.3],"category":"intro"},{"segment":[5,5]}]"#;
        assert_eq!(
            parse(json).unwrap(),
            [
                Segment {
                    start: 0.0,
                    end: 12.3
                },
                Segment {
                    start: 200.5,
                    end: 210.0
                }
            ]
        );
    }
}
