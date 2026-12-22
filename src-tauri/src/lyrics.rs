//! Lyrics from LRCLIB or a `.lrc` file, remembered per video in the Library database.

use async_trait::async_trait;
use serde::{Deserialize, Serialize};

use crate::error::{AppError, Code, Result};
use crate::library::{LibraryRepo, StoredLyrics};
use crate::model::Track;

/// Longest `.lrc` file accepted.
const MAX_LRC: usize = 200 * 1024;
/// A record this far from the Track's duration is another recording.
const MAX_DRIFT_SEC: f64 = 10.0;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Record {
    pub id: i64,
    pub track_name: String,
    pub artist_name: String,
    #[serde(default)]
    pub album_name: Option<String>,
    #[serde(default)]
    pub duration: Option<f64>,
    #[serde(default)]
    pub instrumental: bool,
    #[serde(default)]
    pub plain_lyrics: Option<String>,
    #[serde(default)]
    pub synced_lyrics: Option<String>,
}

#[async_trait]
pub trait LyricsSource: Send + Sync {
    async fn search(&self, title: &str, artist: &str) -> Result<Vec<Record>>;
    async fn get(&self, id: i64) -> Result<Record>;
}

pub struct Lrclib(pub reqwest::Client);

impl Lrclib {
    async fn request<T: serde::de::DeserializeOwned>(&self, url: url::Url) -> Result<T> {
        let network = |e: reqwest::Error| AppError::new(Code::Network, e.to_string());
        let response = self
            .0
            .get(url.as_str())
            .header("User-Agent", concat!("Kumo/", env!("CARGO_PKG_VERSION")))
            .send()
            .await
            .map_err(network)?;
        if response.status() == reqwest::StatusCode::NOT_FOUND {
            return Err(AppError::new(Code::NotFound, "Lyrics not found"));
        }
        let response = response.error_for_status().map_err(network)?;
        response
            .json()
            .await
            .map_err(|e| AppError::new(Code::Parse, e.to_string()))
    }
}

fn endpoint(path: &str) -> url::Url {
    url::Url::parse("https://lrclib.net/api/")
        .and_then(|base| base.join(path))
        .expect("a constant URL")
}

#[async_trait]
impl LyricsSource for Lrclib {
    async fn search(&self, title: &str, artist: &str) -> Result<Vec<Record>> {
        let mut url = endpoint("search");
        url.query_pairs_mut()
            .append_pair("track_name", title)
            .append_pair("artist_name", artist);
        self.request(url).await
    }

    async fn get(&self, id: i64) -> Result<Record> {
        self.request(endpoint(&format!("get/{id}"))).await
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Line {
    pub time_ms: i64,
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Synced,
    Plain,
    Instrumental,
    None,
    Disabled,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Lyrics {
    pub status: Status,
    pub lines: Vec<Line>,
    pub plain: Option<String>,
    pub offset_ms: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Candidate {
    pub id: i64,
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub duration_sec: u32,
    pub synced: bool,
}

/// `mm:ss`, `mm:ss.xx` or `mm:ss.xxx`, in milliseconds.
fn timestamp(tag: &str) -> Option<i64> {
    let (minutes, rest) = tag.split_once(':')?;
    let (seconds, fraction) = rest.split_once('.').unwrap_or((rest, "0"));
    let digits = |s: &str| !s.is_empty() && s.len() <= 4 && s.bytes().all(|b| b.is_ascii_digit());
    if !(digits(minutes) && digits(seconds) && digits(fraction)) || fraction.len() > 3 {
        return None;
    }
    let scale = 10_i64.pow(3 - fraction.len() as u32);
    Some(
        minutes.parse::<i64>().ok()? * 60_000
            + seconds.parse::<i64>().ok()? * 1000
            + fraction.parse::<i64>().ok()? * scale,
    )
}

/// Timed lines in time order. A line may carry several timestamps; other tags are skipped,
/// except `[offset:ms]`, where a positive value shows the words earlier.
pub fn parse_lrc(text: &str) -> Vec<Line> {
    let mut lines = Vec::new();
    let mut offset = 0_i64;
    for raw in text.lines() {
        let mut rest = raw.trim().trim_start_matches('\u{feff}');
        let mut times = Vec::new();
        while let Some((tag, after)) = rest.strip_prefix('[').and_then(|r| r.split_once(']')) {
            if let Some(time) = timestamp(tag) {
                times.push(time);
            } else if let Some(value) = tag.strip_prefix("offset:") {
                offset = value.trim().parse().unwrap_or(0);
            }
            rest = after;
        }
        lines.extend(times.into_iter().map(|time_ms| Line {
            time_ms,
            text: rest.trim().to_string(),
        }));
    }
    for line in &mut lines {
        line.time_ms = line.time_ms.saturating_sub(offset).max(0);
    }
    lines.sort_by_key(|l| l.time_ms);
    lines
}

fn filled(text: &Option<String>) -> bool {
    text.as_deref().is_some_and(|t| !t.trim().is_empty())
}

/// The record to show without asking: synced before plain, then the closest duration.
pub fn pick(records: Vec<Record>, duration_sec: u32) -> Option<Record> {
    let drift = |r: &Record| match (duration_sec, r.duration) {
        (0, _) | (_, None) => 0.0,
        (wanted, Some(found)) => (found - f64::from(wanted)).abs(),
    };
    records
        .into_iter()
        .filter(|r| r.instrumental || filled(&r.synced_lyrics) || filled(&r.plain_lyrics))
        .filter(|r| drift(r) <= MAX_DRIFT_SEC)
        .min_by(|a, b| {
            let rank = |r: &Record| (!filled(&r.synced_lyrics), drift(r));
            rank(a)
                .partial_cmp(&rank(b))
                .unwrap_or(std::cmp::Ordering::Equal)
        })
}

/// "Song (Remastered) [Live]" is searched again as "Song".
fn bare_title(title: &str) -> &str {
    title
        .find(['(', '['])
        .map_or(title, |at| title[..at].trim())
}

async fn search(source: &impl LyricsSource, track: &Track) -> Result<Vec<Record>> {
    let artist = track
        .artists
        .first()
        .map(String::as_str)
        .unwrap_or_default();
    let found = source.search(&track.title, artist).await?;
    let bare = bare_title(&track.title);
    if !found.is_empty() || bare.is_empty() || bare == track.title {
        return Ok(found);
    }
    source.search(bare, artist).await
}

fn show(stored: &StoredLyrics) -> Lyrics {
    let lines = stored.synced.as_deref().map(parse_lrc).unwrap_or_default();
    let status = if stored.disabled {
        Status::Disabled
    } else if !lines.is_empty() {
        Status::Synced
    } else if filled(&stored.plain) {
        Status::Plain
    } else if stored.instrumental {
        Status::Instrumental
    } else {
        Status::None
    };
    Lyrics {
        status,
        lines: if stored.disabled { Vec::new() } else { lines },
        plain: stored.plain.clone().filter(|_| !stored.disabled),
        offset_ms: stored.offset_ms,
    }
}

fn keep(stored: &mut StoredLyrics, record: Record) {
    stored.synced = record.synced_lyrics;
    stored.plain = record.plain_lyrics;
    stored.instrumental = record.instrumental;
}

fn has_content(s: &StoredLyrics) -> bool {
    s.instrumental || filled(&s.synced) || filled(&s.plain)
}

/// The saved lyrics, else the best match from the source. "Nothing found" is not saved,
/// so a later visit asks again.
pub async fn load(
    source: &impl LyricsSource,
    library: &LibraryRepo,
    track: &Track,
) -> Result<Lyrics> {
    let mut stored = library.lyrics(&track.video_id)?.unwrap_or_default();
    if stored.disabled || has_content(&stored) {
        return Ok(show(&stored));
    }
    if let Some(record) = pick(search(source, track).await?, track.duration_sec) {
        keep(&mut stored, record);
        library.save_lyrics(&track.video_id, &stored)?;
    }
    Ok(show(&stored))
}

pub async fn candidates(source: &impl LyricsSource, track: &Track) -> Result<Vec<Candidate>> {
    Ok(search(source, track)
        .await?
        .into_iter()
        .filter(|r| filled(&r.synced_lyrics) || filled(&r.plain_lyrics))
        .map(|r| Candidate {
            synced: filled(&r.synced_lyrics),
            id: r.id,
            title: r.track_name,
            artist: r.artist_name,
            album: r.album_name,
            duration_sec: r.duration.unwrap_or(0.0) as u32,
        })
        .collect())
}

fn update(
    library: &LibraryRepo,
    video_id: &str,
    change: impl FnOnce(&mut StoredLyrics),
) -> Result<()> {
    let mut stored = library.lyrics(video_id)?.unwrap_or_default();
    change(&mut stored);
    library.save_lyrics(video_id, &stored)
}

pub async fn choose(
    source: &impl LyricsSource,
    library: &LibraryRepo,
    video_id: &str,
    id: i64,
) -> Result<()> {
    let record = source.get(id).await?;
    update(library, video_id, |s| {
        keep(s, record);
        s.disabled = false;
    })
}

pub fn import(library: &LibraryRepo, video_id: &str, text: &str) -> Result<()> {
    if text.len() > MAX_LRC || parse_lrc(text).is_empty() {
        return Err(AppError::new(Code::InvalidInput, "Not a usable .lrc file"));
    }
    update(library, video_id, |s| {
        s.synced = Some(text.to_string());
        s.plain = None;
        s.instrumental = false;
        s.disabled = false;
    })
}

pub fn set_offset(library: &LibraryRepo, video_id: &str, offset_ms: i64) -> Result<()> {
    update(library, video_id, |s| {
        s.offset_ms = offset_ms.clamp(-60_000, 60_000)
    })
}

pub fn set_disabled(library: &LibraryRepo, video_id: &str, disabled: bool) -> Result<()> {
    update(library, video_id, |s| s.disabled = disabled)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    const FIXTURE: &str = include_str!("../tests/fixtures/lrclib/search.json");

    struct Fake(AtomicUsize);

    #[async_trait]
    impl LyricsSource for Fake {
        async fn search(&self, title: &str, _artist: &str) -> Result<Vec<Record>> {
            self.0.fetch_add(1, Ordering::SeqCst);
            if title.contains('(') {
                return Ok(Vec::new());
            }
            Ok(serde_json::from_str(FIXTURE).unwrap())
        }

        async fn get(&self, id: i64) -> Result<Record> {
            let all: Vec<Record> = serde_json::from_str(FIXTURE).unwrap();
            all.into_iter()
                .find(|r| r.id == id)
                .ok_or_else(|| AppError::new(Code::NotFound, "gone"))
        }
    }

    fn repo() -> (tempfile::TempDir, LibraryRepo) {
        let dir = tempfile::tempdir().unwrap();
        let repo = LibraryRepo::open(&dir.path().join("kumo.db")).unwrap();
        (dir, repo)
    }

    fn track(title: &str) -> Track {
        Track {
            video_id: "v".into(),
            title: title.into(),
            artists: vec!["Artist".into()],
            artist_id: None,
            album: None,
            duration_sec: 200,
            thumbnail_url: None,
            explicit: false,
        }
    }

    #[test]
    fn parses_tags_repeats_and_offset() {
        let lines = parse_lrc(
            "[ar:x]\n[offset:+500]\n[00:10.50][00:01.5]Twice\n[00:03]Once\n[bad]no\nplain",
        );
        let got: Vec<_> = lines.iter().map(|l| (l.time_ms, l.text.as_str())).collect();
        assert_eq!(got, [(1000, "Twice"), (2500, "Once"), (10000, "Twice")]);
    }

    #[test]
    fn strips_bracketed_suffixes_only() {
        assert_eq!(bare_title("Song (Live) [HD]"), "Song");
        assert_eq!(bare_title("Plain Song"), "Plain Song");
    }

    #[tokio::test]
    async fn picks_synced_close_to_the_duration_then_remembers_it() {
        let (_dir, library) = repo();
        let source = Fake(AtomicUsize::new(0));
        let first = load(&source, &library, &track("Song (Live)"))
            .await
            .unwrap();
        assert_eq!(first.status, Status::Synced);
        assert_eq!(first.lines[0].text, "Right one");
        assert_eq!(source.0.load(Ordering::SeqCst), 2);
        set_offset(&library, "v", 500).unwrap();
        let again = load(&source, &library, &track("Song (Live)"))
            .await
            .unwrap();
        assert_eq!(again.offset_ms, 500);
        assert_eq!(source.0.load(Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn choose_import_and_disable() {
        let (_dir, library) = repo();
        let source = Fake(AtomicUsize::new(0));
        let list = candidates(&source, &track("Song")).await.unwrap();
        assert_eq!(list.len(), 3);
        choose(&source, &library, "v", 3).await.unwrap();
        let chosen = load(&source, &library, &track("Song")).await.unwrap();
        assert_eq!(chosen.status, Status::Plain);
        assert!(import(&library, "v", "no timestamps").is_err());
        import(&library, "v", "[00:02.00]Mine").unwrap();
        let mine = load(&source, &library, &track("Song")).await.unwrap();
        assert_eq!(mine.lines[0].text, "Mine");
        set_disabled(&library, "v", true).unwrap();
        let off = load(&source, &library, &track("Song")).await.unwrap();
        assert_eq!(off.status, Status::Disabled);
        assert!(off.lines.is_empty());
    }
}
