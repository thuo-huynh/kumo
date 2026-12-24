//! Lyrics that YouTube Music itself shows with a video, read the way its Android app does:
//! only that app is told their times. Nobody signs in, and only YouTube, which plays the
//! Track anyway, learns of it.

use async_trait::async_trait;
use serde_json::{json, Value};

use crate::error::{AppError, Code, Result};
use crate::lyrics::{stamp, LyricsSource, Query, Record};
use crate::origin::is_youtube;

const ANDROID: &str = "7.21.50";
const WEB: &str = "1.20261201.01.00";

pub struct YouTubeMusic(pub reqwest::Client);

/// What the app is answered: `.lrc` text or only words, and whose they are.
#[derive(Debug, Default, PartialEq)]
struct Words {
    synced: Option<String>,
    plain: Option<String>,
    credit: Option<String>,
}

/// The page with the lyrics in what is said about a video.
fn page(next: &Value) -> Option<&str> {
    next.pointer(
        "/contents/singleColumnMusicWatchNextResultsRenderer/tabbedRenderer\
         /watchNextTabbedResultsRenderer/tabs",
    )?
    .as_array()?
    .iter()
    .filter_map(|tab| {
        tab.pointer("/tabRenderer/endpoint/browseEndpoint/browseId")?
            .as_str()
    })
    .find(|id| id.starts_with("MPLYt"))
}

/// `None` when it says that there are no lyrics.
fn read(answer: &Value) -> Result<Option<Words>> {
    let changed = || AppError::new(Code::Parse, "YouTube Music's lyrics have a new shape");
    let model = answer
        .pointer("/contents/elementRenderer/newElement/type/componentType/model")
        .ok_or_else(changed)?;
    if model.get("musicMessageModel").is_some() {
        return Ok(None);
    }
    let data = model
        .pointer("/timedLyricsModel/lyricsData")
        .ok_or_else(changed)?;
    let lines = data
        .get("timedLyricsData")
        .and_then(Value::as_array)
        .ok_or_else(changed)?;
    let mut timed = Vec::new();
    let mut plain = Vec::new();
    for line in lines {
        let text = line["lyricLine"].as_str().ok_or_else(changed)?.trim();
        // A break without words, as an empty line in `.lrc`.
        let text = if text.chars().all(|c| c == '♪' || c.is_whitespace()) {
            ""
        } else {
            text
        };
        plain.push(text);
        // The space keeps "[Chorus]" from being taken for a tag.
        let start = line
            .pointer("/cueRange/startTimeMilliseconds")
            .and_then(|ms| ms.as_str()?.parse::<i64>().ok());
        timed.extend(start.map(|ms| format!("[{}] {text}", stamp(ms))));
    }
    let words = plain.join("\n").trim().to_string();
    if words.is_empty() {
        return Ok(None);
    }
    let credit = data
        .get("sourceMessage")
        .and_then(Value::as_str)
        .map(|said| said.split_once(": ").map_or(said, |(_, name)| name).trim())
        .filter(|name| !name.is_empty())
        .map(str::to_string);
    Ok(Some(Words {
        // A line without a time would never be shown.
        synced: (timed.len() == lines.len()).then(|| timed.join("\n")),
        plain: Some(words),
        credit,
    }))
}

impl YouTubeMusic {
    /// The id of its one record of a video. LRCLIB's are above it, NetEase's below.
    pub const ID: i64 = 0;

    async fn request(&self, endpoint: &str, client: Value, mut body: Value) -> Result<Value> {
        let network = |e: reqwest::Error| AppError::new(Code::Network, e.to_string());
        let agent = if client["clientName"] == "ANDROID_MUSIC" {
            format!("com.google.android.apps.youtube.music/{ANDROID} (Linux; U; Android 14)")
        } else {
            "Mozilla/5.0".to_string()
        };
        body["context"] = json!({ "client": client });
        self.0
            .post(format!(
                "https://music.youtube.com/youtubei/v1/{endpoint}?prettyPrint=false"
            ))
            .header("User-Agent", agent)
            .header("Origin", "https://music.youtube.com")
            .json(&body)
            .send()
            .await
            .map_err(network)?
            .error_for_status()
            .map_err(network)?
            .json()
            .await
            .map_err(|e| AppError::new(Code::Parse, e.to_string()))
    }

    async fn words(&self, video_id: &str) -> Result<Option<Words>> {
        if !is_youtube(video_id) {
            return Ok(None);
        }
        // The app's answer to this one is a hundred times as large as the site's.
        let web = json!({ "clientName": "WEB_REMIX", "clientVersion": WEB, "hl": "en" });
        let next = self
            .request("next", web, json!({ "videoId": video_id }))
            .await?;
        let Some(page) = page(&next) else {
            return Ok(None);
        };
        let app = json!({
            "clientName": "ANDROID_MUSIC", "clientVersion": ANDROID, "hl": "en",
            "androidSdkVersion": 34, "osName": "Android", "osVersion": "14",
        });
        let answer = self
            .request("browse", app, json!({ "browseId": page }))
            .await?;
        read(&answer)
    }
}

fn record(words: Words, title: &str, artist: &str, seconds: u32) -> Record {
    Record {
        id: YouTubeMusic::ID,
        track_name: title.into(),
        artist_name: artist.into(),
        album_name: None,
        // It is asked about the video itself.
        duration: (seconds > 0).then_some(f64::from(seconds)),
        instrumental: false,
        plain_lyrics: words.plain,
        synced_lyrics: words.synced,
        lyricsfile: None,
        has_word_sync: false,
        credit: words.credit,
    }
}

#[async_trait]
impl LyricsSource for YouTubeMusic {
    async fn search(&self, query: Query<'_>) -> Result<Vec<Record>> {
        let words = self.words(query.video_id).await?;
        Ok(words
            .map(|w| record(w, query.title, query.artist, query.seconds))
            .into_iter()
            .collect())
    }

    async fn get(&self, video_id: &str, _: i64) -> Result<Record> {
        let words = self.words(video_id).await?;
        words
            .map(|w| record(w, "", "", 0))
            .ok_or_else(|| AppError::new(Code::NotFound, "Lyrics not found"))
    }

    fn by_title(&self) -> bool {
        false
    }

    fn has_words(&self) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lyrics::parse_lrc;

    fn saved(name: &str) -> Value {
        let all: Value =
            serde_json::from_str(include_str!("../tests/fixtures/ytmusic/lyrics.json")).unwrap();
        all[name].clone()
    }

    #[test]
    fn reads_timed_lines_and_whose_they_are() {
        let words = read(&saved("timed")).unwrap().unwrap();
        assert_eq!(words.credit.as_deref(), Some("Musixmatch"));
        let lines = parse_lrc(&words.synced.unwrap());
        let got: Vec<_> = lines.iter().map(|l| (l.time_ms, l.text.as_str())).collect();
        // "♪" is a break, and what stands in brackets is sung or said, not a tag.
        assert_eq!(got[..2], [(0, ""), (16_120, "Line 2")]);
        assert_eq!(got[4].1, "[Line 5]");
    }

    #[test]
    fn a_music_video_may_have_only_words() {
        let words = read(&saved("untimed")).unwrap().unwrap();
        assert_eq!(words.synced, None);
        assert_eq!(words.plain.as_deref(), Some("Line 1\nLine 2\nLine 3"));
        assert_eq!(words.credit.as_deref(), Some("LyricFind"));
    }

    #[test]
    fn knows_none_from_not_understood() {
        assert_eq!(read(&saved("none")).unwrap(), None);
        assert!(read(&json!({ "contents": {} })).is_err());
        assert_eq!(page(&saved("next")), Some("MPLYt_page"));
        assert_eq!(page(&json!({})), None);
    }

    #[tokio::test]
    async fn is_asked_about_youtube_videos_only() {
        // An address that cannot be reached, were it asked.
        let source = YouTubeMusic(
            reqwest::Client::builder()
                .proxy(reqwest::Proxy::all("http://127.0.0.1:9").unwrap())
                .build()
                .unwrap(),
        );
        let query = |video_id| Query {
            video_id,
            title: "Song",
            artist: "Artist",
            seconds: 200,
        };
        assert!(source.search(query("local:1")).await.unwrap().is_empty());
        assert!(source.search(query("ORrFJ63nlcA")).await.is_err());
    }

    /// `cargo test --lib youtube_lyrics -- --ignored`
    #[tokio::test]
    #[ignore = "asks YouTube Music"]
    async fn live() {
        let source = YouTubeMusic(reqwest::Client::new());
        let song = source.words("ORrFJ63nlcA").await.unwrap().unwrap();
        assert!(parse_lrc(&song.synced.unwrap()).len() > 20);
        assert!(song.credit.is_some());
        let video = source.words("2Vv-BfVoq4g").await.unwrap().unwrap();
        assert!(video.plain.unwrap().lines().count() > 20);
        assert_eq!(source.words("FNbT75NoaAI").await.unwrap(), None);
    }
}
