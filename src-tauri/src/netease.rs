//! Lyrics from NetEase Cloud Music, spoken to without an agreement and only when the user
//! adds it. Some of them are timed word by word.

use async_trait::async_trait;
use serde::{de::DeserializeOwned, Deserialize};

use crate::error::{AppError, Code, Result};
use crate::lyrics::{bare_title, LyricsSource, Record, MAX_DRIFT_SEC};

/// Lyrics are fetched one song at a time; this many at most for a search.
const MOST: usize = 3;

pub struct NetEase(pub reqwest::Client);

#[derive(Deserialize)]
struct Found {
    #[serde(default)]
    result: Songs,
}

#[derive(Default, Deserialize)]
struct Songs {
    #[serde(default)]
    songs: Vec<Song>,
}

#[derive(Clone, Deserialize)]
struct Song {
    id: i64,
    name: String,
    #[serde(default)]
    artists: Vec<Named>,
    /// In milliseconds.
    #[serde(default)]
    duration: f64,
}

#[derive(Clone, Deserialize)]
struct Named {
    #[serde(default)]
    name: String,
}

#[derive(Default, Deserialize)]
struct Answer {
    lrc: Option<Text>,
    yrc: Option<Text>,
}

#[derive(Deserialize)]
struct Text {
    lyric: Option<String>,
}

/// `[1000,900](1000,400,0)One (1400,500,0)two` as an enhanced `.lrc` line.
fn enhanced(yrc: &str) -> Option<String> {
    let time = |ms: i64| {
        let ms = ms.max(0);
        format!("{:02}:{:02}.{:03}", ms / 60_000, ms / 1000 % 60, ms % 1000)
    };
    // The credits above the words are JSON; they have no such head.
    let line = |raw: &str| -> Option<String> {
        let (head, mut rest) = raw.trim().strip_prefix('[')?.split_once(']')?;
        let start: i64 = head.split(',').next()?.parse().ok()?;
        let mut out = format!("[{}]", time(start));
        while let Some((at, after)) = tag(rest) {
            // Words can hold brackets of their own, so look for the next real tag.
            let end = after
                .match_indices('(')
                .map(|(i, _)| i)
                .find(|&i| tag(&after[i..]).is_some())
                .unwrap_or(after.len());
            out.push_str(&format!("<{}>{}", time(at), &after[..end]));
            rest = &after[end..];
        }
        Some(out)
    };
    let lines: Vec<String> = yrc.lines().filter_map(line).collect();
    (!lines.is_empty()).then(|| lines.join("\n"))
}

/// The start in a leading `(start,length,0)`, and what follows it.
fn tag(text: &str) -> Option<(i64, &str)> {
    let (inside, after) = text.strip_prefix('(')?.split_once(')')?;
    let numbers: Vec<i64> = inside
        .split(',')
        .map(|n| n.parse().ok())
        .collect::<Option<_>>()?;
    match numbers[..] {
        [start, _, _] => Some((start, after)),
        _ => None,
    }
}

fn fits(song: &Song, title: &str, artist: &str, seconds: u32) -> bool {
    let plain = |text: &str| bare_title(text).to_lowercase();
    let (name, wanted) = (plain(&song.name), plain(title));
    let artist = artist.to_lowercase();
    let same_artist = song.artists.iter().any(|a| {
        let a = a.name.to_lowercase();
        !a.is_empty() && !artist.is_empty() && (a.contains(&artist) || artist.contains(&a))
    });
    let drift = (song.duration / 1000.0 - f64::from(seconds)).abs();
    name == wanted && same_artist && (seconds == 0 || drift <= MAX_DRIFT_SEC)
}

fn record(song: Song, answer: Answer) -> Option<Record> {
    let text = |t: Option<Text>| t.and_then(|t| t.lyric).filter(|t| !t.trim().is_empty());
    let words = text(answer.yrc).and_then(|yrc| enhanced(&yrc));
    // What it says in place of missing lyrics.
    let lines = text(answer.lrc).filter(|lrc| !lrc.contains("暂无歌词"));
    let instrumental = lines.as_deref().is_some_and(|l| l.contains("纯音乐"));
    let has_word_sync = words.is_some();
    let synced_lyrics = words.or(lines.filter(|_| !instrumental));
    (instrumental || synced_lyrics.is_some()).then(|| Record {
        id: -song.id,
        track_name: song.name,
        artist_name: song
            .artists
            .into_iter()
            .map(|a| a.name)
            .collect::<Vec<_>>()
            .join(", "),
        album_name: None,
        duration: (song.duration > 0.0).then_some(song.duration / 1000.0),
        instrumental,
        plain_lyrics: None,
        synced_lyrics,
        lyricsfile: None,
        has_word_sync,
    })
}

impl NetEase {
    /// Ids from here are kept below zero, so that they are not taken for LRCLIB's.
    pub fn owns(id: i64) -> bool {
        id < 0
    }

    async fn request<T: DeserializeOwned>(
        &self,
        path: &str,
        query: &[(&str, String)],
    ) -> Result<T> {
        let network = |e: reqwest::Error| AppError::new(Code::Network, e.to_string());
        let mut url = url::Url::parse("https://music.163.com/api/")
            .and_then(|base| base.join(path))
            .map_err(|e| AppError::new(Code::Internal, e.to_string()))?;
        url.query_pairs_mut().extend_pairs(query);
        self.0
            .get(url.as_str())
            .header("User-Agent", concat!("Kumo/", env!("CARGO_PKG_VERSION")))
            .send()
            .await
            .map_err(network)?
            .error_for_status()
            .map_err(network)?
            .json()
            .await
            .map_err(|e| AppError::new(Code::Parse, e.to_string()))
    }

    async fn words(&self, id: i64) -> Result<Answer> {
        let mut query = vec![("id", id.to_string()), ("cp", "false".into())];
        for version in ["tv", "lv", "rv", "kv", "yv", "ytv", "yrv"] {
            query.push((version, "0".into()));
        }
        self.request("song/lyric/v1", &query).await
    }
}

#[async_trait]
impl LyricsSource for NetEase {
    async fn search(&self, title: &str, artist: &str, seconds: u32) -> Result<Vec<Record>> {
        let query = [
            ("type", "1".to_string()),
            ("limit", "10".to_string()),
            ("s", format!("{title} {artist}")),
        ];
        let found: Found = self.request("search/get", &query).await?;
        let songs = found.result.songs.into_iter();
        let mut records = Vec::new();
        for song in songs.filter(|s| fits(s, title, artist, seconds)).take(MOST) {
            let answer = self.words(song.id).await?;
            records.extend(record(song, answer));
        }
        Ok(records)
    }

    /// Only the words: the song itself was chosen from a list that named it.
    async fn get(&self, id: i64) -> Result<Record> {
        let song = Song {
            id: -id,
            name: String::new(),
            artists: Vec::new(),
            duration: 0.0,
        };
        let answer = self.words(song.id).await?;
        record(song, answer).ok_or_else(|| AppError::new(Code::NotFound, "Lyrics not found"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lyrics::parse_lrc;

    fn song(name: &str, artist: &str, seconds: f64) -> Song {
        Song {
            id: 5,
            name: name.into(),
            artists: vec![Named {
                name: artist.into(),
            }],
            duration: seconds * 1000.0,
        }
    }

    fn answer(lrc: &str, yrc: &str) -> Answer {
        let text = |t: &str| {
            Some(Text {
                lyric: Some(t.into()),
            })
        };
        Answer {
            lrc: text(lrc),
            yrc: text(yrc),
        }
    }

    #[test]
    fn reads_timed_words_and_skips_credits() {
        let yrc = "{\"t\":0,\"c\":[{\"tx\":\"x\"}]}\n[1000,900](1000,400,0)One (1400,300,0)(ooh) (1700,200,0)two";
        let lines = parse_lrc(&enhanced(yrc).unwrap());
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].text, "One (ooh) two");
        let at: Vec<_> = lines[0].words.iter().map(|w| w.time_ms).collect();
        assert_eq!(at, [1000, 1400, 1700]);
    }

    #[test]
    fn prefers_words_and_knows_what_missing_looks_like() {
        let both = record(song("S", "A", 1.0), answer("[00:01.00]x", "[1,1](1,1,0)x")).unwrap();
        assert!(both.has_word_sync && NetEase::owns(both.id));
        let lines = record(song("S", "A", 1.0), answer("[00:01.00]x", "")).unwrap();
        assert!(!lines.has_word_sync);
        assert!(record(song("S", "A", 1.0), answer("[00:00.00]暂无歌词", "")).is_none());
        let none = record(song("S", "A", 1.0), answer("[00:00.00]纯音乐，请欣赏", ""));
        assert!(none.unwrap().instrumental);
    }

    #[test]
    fn covers_and_other_cuts_do_not_fit() {
        assert!(fits(
            &song("Hello", "Adele", 295.0),
            "Hello (Official Video)",
            "adele",
            296
        ));
        assert!(!fits(
            &song("Hello", "Someone", 295.0),
            "Hello",
            "Adele",
            296
        ));
        assert!(!fits(&song("Hello", "Adele", 254.0), "Hello", "Adele", 296));
    }
}
