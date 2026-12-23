//! Lyrics from LRCLIB or a `.lrc` file, remembered per video in the Library database.

use async_trait::async_trait;
use serde::{Deserialize, Serialize};

use crate::error::{AppError, Code, Result};
use crate::library::{LibraryRepo, StoredLyrics};
use crate::model::Track;

/// Longest `.lrc` file accepted.
const MAX_LRC: usize = 200 * 1024;
/// A record this far from the Track's duration is another recording.
pub(crate) const MAX_DRIFT_SEC: f64 = 10.0;
/// Words timed on another cut are worse than lines timed on this one.
const WORD_DRIFT_SEC: f64 = 2.0;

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
    /// YAML that can time each word.
    #[serde(default)]
    pub lyricsfile: Option<String>,
    #[serde(default)]
    pub has_word_sync: bool,
}

#[async_trait]
pub trait LyricsSource: Send + Sync {
    /// `seconds` is the Track's length, 0 when it is not known.
    async fn search(&self, title: &str, artist: &str, seconds: u32) -> Result<Vec<Record>>;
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
    async fn search(&self, title: &str, artist: &str, _: u32) -> Result<Vec<Record>> {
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
    /// Empty when only the line is timed. Together they spell `text`.
    pub words: Vec<Word>,
    pub voice: Voice,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Word {
    pub time_ms: i64,
    pub text: String,
}

/// Who sings a line, as `v1:`, `v2:` and `[bg:]` say in enhanced `.lrc` files.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Voice {
    Lead,
    Second,
    Background,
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
    pub words: bool,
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

/// The words of an enhanced line, `<00:01.00>One <00:01.50>two`. What comes before the first
/// time belongs to `start`. Empty when nothing is timed.
fn words(text: &str, start: i64) -> Vec<Word> {
    let mut found: Vec<Word> = Vec::new();
    let mut timed = false;
    let mut time_ms = start;
    let mut push = |time_ms, text: &str| {
        if !text.trim().is_empty() {
            found.push(Word {
                time_ms,
                text: text.to_string(),
            });
        }
    };
    let mut from = 0;
    for (at, _) in text.match_indices('<') {
        let Some((tag, _)) = text[at + 1..].split_once('>') else {
            break;
        };
        let Some(next) = timestamp(tag) else { continue };
        push(time_ms, &text[from..at]);
        time_ms = next;
        from = at + tag.len() + 2;
        timed = true;
    }
    push(time_ms, &text[from..]);
    if !timed {
        return Vec::new();
    }
    if let Some(first) = found.first_mut() {
        first.text = first.text.trim_start().to_string();
    }
    if let Some(last) = found.last_mut() {
        last.text = last.text.trim_end().to_string();
    }
    found
}

fn line(time_ms: i64, text: &str, voice: Voice) -> Line {
    let words = words(text, time_ms);
    Line {
        time_ms,
        text: if words.is_empty() {
            text.trim().to_string()
        } else {
            words.iter().map(|w| w.text.as_str()).collect()
        },
        words,
        voice,
    }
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
            } else if let Some(sung) = tag.strip_prefix("bg:") {
                let mut echo = line(0, sung, Voice::Background);
                if let Some(first) = echo.words.first() {
                    echo.time_ms = first.time_ms;
                    lines.push(echo);
                }
            }
            rest = after;
        }
        let (voice, sung) = match rest.trim_start() {
            r if r.starts_with("v1:") => (Voice::Lead, &r[3..]),
            r if r.starts_with("v2:") => (Voice::Second, &r[3..]),
            r => (Voice::Lead, r),
        };
        // Words are timed for one singing of the line only.
        let repeated = times.len() > 1;
        lines.extend(times.into_iter().map(|time_ms| {
            let mut line = line(time_ms, sung, voice);
            if repeated {
                line.words.clear();
            }
            line
        }));
    }
    for line in &mut lines {
        line.time_ms = line.time_ms.saturating_sub(offset).max(0);
        for word in &mut line.words {
            word.time_ms = word.time_ms.saturating_sub(offset).max(0);
        }
    }
    lines.sort_by_key(|l| l.time_ms);
    lines
}

fn filled(text: &Option<String>) -> bool {
    text.as_deref().is_some_and(|t| !t.trim().is_empty())
}

#[derive(Deserialize)]
struct Lyricsfile {
    #[serde(default)]
    lines: Vec<FileLine>,
}

#[derive(Deserialize)]
struct FileLine {
    #[serde(default)]
    text: String,
    start_ms: i64,
    #[serde(default)]
    words: Vec<FileWord>,
}

#[derive(Deserialize)]
struct FileWord {
    text: String,
    start_ms: i64,
}

/// LRCLIB's word-timed YAML as an enhanced `.lrc`, the one form Kumo stores.
fn enhanced(yaml: &str) -> Option<String> {
    let file: Lyricsfile = serde_yaml_ng::from_str(yaml).ok()?;
    let time = |ms: i64| {
        let ms = ms.max(0);
        format!("{:02}:{:02}.{:03}", ms / 60_000, ms / 1000 % 60, ms % 1000)
    };
    let one_line = |text: &str| text.replace(['\n', '\r'], " ");
    let lines: Vec<String> = file
        .lines
        .iter()
        .map(|l| {
            let sung = if l.words.is_empty() {
                one_line(&l.text)
            } else {
                l.words
                    .iter()
                    .map(|w| format!("<{}>{}", time(w.start_ms), one_line(&w.text)))
                    .collect()
            };
            format!("[{}]{sung}", time(l.start_ms))
        })
        .collect();
    (!lines.is_empty()).then(|| lines.join("\n"))
}

/// The record to show without asking: synced before plain, timed by the word if it is surely
/// the same recording, then the closest duration.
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
            let rank = |r: &Record| {
                let words = r.has_word_sync && drift(r) <= WORD_DRIFT_SEC;
                (!filled(&r.synced_lyrics), !words, drift(r))
            };
            rank(a)
                .partial_cmp(&rank(b))
                .unwrap_or(std::cmp::Ordering::Equal)
        })
}

/// "Song (Remastered) [Live]" is searched again as "Song".
pub(crate) fn bare_title(title: &str) -> &str {
    title
        .find(['(', '['])
        .map_or(title, |at| title[..at].trim())
}

async fn search(source: &dyn LyricsSource, track: &Track) -> Result<Vec<Record>> {
    let artist = track
        .artists
        .first()
        .map(String::as_str)
        .unwrap_or_default();
    let seconds = track.duration_sec;
    let found = source.search(&track.title, artist, seconds).await?;
    let bare = bare_title(&track.title);
    if !found.is_empty() || bare.is_empty() || bare == track.title {
        return Ok(found);
    }
    source.search(bare, artist, seconds).await
}

/// The first source with timed words wins, else the first with timed lines, else any words.
/// A source that fails matters only when no other one knows the Track.
async fn best(sources: &[Box<dyn LyricsSource>], track: &Track) -> Result<Option<Record>> {
    let rank = |r: &Record| (!r.has_word_sync, !filled(&r.synced_lyrics));
    let mut best: Option<Record> = None;
    let mut failed = None;
    for source in sources {
        match search(source.as_ref(), track).await {
            Ok(found) => {
                if let Some(record) = pick(found, track.duration_sec) {
                    if best.as_ref().is_none_or(|b| rank(&record) < rank(b)) {
                        best = Some(record);
                    }
                }
            }
            Err(e) => failed = failed.or(Some(e)),
        }
        if best.as_ref().is_some_and(|b| b.has_word_sync) {
            break;
        }
    }
    match (best, failed) {
        (None, Some(e)) => Err(e),
        (best, _) => Ok(best),
    }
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
    let words = record
        .lyricsfile
        .as_deref()
        .filter(|_| record.has_word_sync)
        .and_then(enhanced)
        .filter(|lrc| !parse_lrc(lrc).is_empty());
    stored.synced = words.or(record.synced_lyrics);
    stored.plain = record.plain_lyrics;
    stored.instrumental = record.instrumental;
}

fn has_content(s: &StoredLyrics) -> bool {
    s.instrumental || filled(&s.synced) || filled(&s.plain)
}

/// The saved lyrics, else the best match from the source. "Nothing found" is not saved,
/// so a later visit asks again.
pub async fn load(
    sources: &[Box<dyn LyricsSource>],
    library: &LibraryRepo,
    track: &Track,
) -> Result<Lyrics> {
    let mut stored = library.lyrics(&track.video_id)?.unwrap_or_default();
    if stored.disabled || has_content(&stored) {
        return Ok(show(&stored));
    }
    if let Some(record) = best(sources, track).await? {
        keep(&mut stored, record);
        library.save_lyrics(&track.video_id, &stored)?;
    }
    Ok(show(&stored))
}

pub async fn candidates(
    sources: &[Box<dyn LyricsSource>],
    track: &Track,
) -> Result<Vec<Candidate>> {
    let mut found = Vec::new();
    let mut failed = None;
    for source in sources {
        match search(source.as_ref(), track).await {
            Ok(records) => found.extend(records),
            Err(e) => failed = failed.or(Some(e)),
        }
    }
    if let (true, Some(e)) = (found.is_empty(), failed) {
        return Err(e);
    }
    Ok(found
        .into_iter()
        .filter(|r| filled(&r.synced_lyrics) || filled(&r.plain_lyrics))
        .map(|r| Candidate {
            synced: filled(&r.synced_lyrics),
            words: r.has_word_sync,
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
    source: &dyn LyricsSource,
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
    use std::sync::Arc;

    const FIXTURE: &str = include_str!("../tests/fixtures/lrclib/search.json");

    #[derive(Clone, Default)]
    struct Fake(Arc<AtomicUsize>);

    #[async_trait]
    impl LyricsSource for Fake {
        async fn search(&self, title: &str, _: &str, _: u32) -> Result<Vec<Record>> {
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
    fn times_words_voices_and_echoes() {
        let lines = parse_lrc(
            "[offset:100]\n[00:01.10]v2:<00:01.10>One <00:01.60>two\n[bg:<00:02.10>(ooh)]\n[00:03.10]a <b> c",
        );
        assert_eq!(lines[0].text, "One two");
        assert_eq!(lines[0].voice, Voice::Second);
        let at: Vec<_> = lines[0].words.iter().map(|w| w.time_ms).collect();
        assert_eq!(at, [1000, 1500]);
        assert_eq!(
            (lines[1].time_ms, lines[1].voice),
            (2000, Voice::Background)
        );
        assert_eq!(lines[2].text, "a <b> c");
        assert!(lines[2].words.is_empty());
    }

    fn worded(duration: f64) -> Record {
        serde_json::from_value(serde_json::json!({
            "id": 9, "trackName": "Song", "artistName": "Artist", "duration": duration,
            "syncedLyrics": "[00:01.00]One two", "hasWordSync": true,
            "lyricsfile": "version: '1.0'\nlines:\n- text: One two\n  start_ms: 1000\n  words:\n  - text: 'One '\n    start_ms: 1005\n  - text: two\n    start_ms: 1500\n",
        }))
        .unwrap()
    }

    #[test]
    fn prefers_timed_words_of_the_same_recording() {
        let mut all: Vec<Record> = serde_json::from_str(FIXTURE).unwrap();
        all.push(worded(205.0));
        assert_eq!(pick(all.clone(), 200).unwrap().id, 2);
        all.push(worded(201.9));
        let best = pick(all, 200).unwrap();
        assert_eq!(best.id, 9);
        let mut stored = StoredLyrics::default();
        keep(&mut stored, best);
        let shown = show(&stored);
        assert_eq!(shown.lines[0].text, "One two");
        assert_eq!(shown.lines[0].words[0].time_ms, 1005);
    }

    /// Answers every search with these, or fails.
    struct Fixed(Option<Vec<Record>>);

    #[async_trait]
    impl LyricsSource for Fixed {
        async fn search(&self, _: &str, _: &str, _: u32) -> Result<Vec<Record>> {
            self.0
                .clone()
                .ok_or_else(|| AppError::new(Code::Network, "down"))
        }

        async fn get(&self, _: i64) -> Result<Record> {
            Err(AppError::new(Code::NotFound, "gone"))
        }
    }

    #[tokio::test]
    async fn sources_are_asked_in_order_and_timed_words_win() {
        let all: Vec<Record> = serde_json::from_str(FIXTURE).unwrap();
        let sources = |answers: Vec<Option<Vec<Record>>>| -> Vec<Box<dyn LyricsSource>> {
            answers
                .into_iter()
                .map(|a| Box::new(Fixed(a)) as Box<dyn LyricsSource>)
                .collect()
        };
        let song = track("Song");
        let words = Some(vec![worded(200.0)]);
        let id = |r: Option<Record>| r.map(|r| r.id);
        let lines = Some(all.clone());
        let found = best(&sources(vec![lines.clone(), words]), &song).await;
        assert_eq!(id(found.unwrap()), Some(9));
        let mut other = all[1].clone();
        other.id = 20;
        let found = best(&sources(vec![lines.clone(), Some(vec![other])]), &song).await;
        assert_eq!(id(found.unwrap()), Some(2));
        let found = best(&sources(vec![None, lines]), &song).await;
        assert_eq!(id(found.unwrap()), Some(2));
        assert!(best(&sources(vec![None, Some(vec![])]), &song)
            .await
            .is_err());
    }

    #[test]
    fn a_broken_lyricsfile_falls_back_to_lines() {
        let mut record = worded(200.0);
        record.lyricsfile = Some("lines: [".into());
        let mut stored = StoredLyrics::default();
        keep(&mut stored, record);
        assert_eq!(stored.synced.as_deref(), Some("[00:01.00]One two"));
    }

    #[test]
    fn strips_bracketed_suffixes_only() {
        assert_eq!(bare_title("Song (Live) [HD]"), "Song");
        assert_eq!(bare_title("Plain Song"), "Plain Song");
    }

    #[tokio::test]
    async fn picks_synced_close_to_the_duration_then_remembers_it() {
        let (_dir, library) = repo();
        let source = Fake::default();
        let sources: Vec<Box<dyn LyricsSource>> = vec![Box::new(source.clone())];
        let first = load(&sources, &library, &track("Song (Live)"))
            .await
            .unwrap();
        assert_eq!(first.status, Status::Synced);
        assert_eq!(first.lines[0].text, "Right one");
        assert_eq!(source.0.load(Ordering::SeqCst), 2);
        set_offset(&library, "v", 500).unwrap();
        let again = load(&sources, &library, &track("Song (Live)"))
            .await
            .unwrap();
        assert_eq!(again.offset_ms, 500);
        assert_eq!(source.0.load(Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn choose_import_and_disable() {
        let (_dir, library) = repo();
        let source = Fake::default();
        let sources: Vec<Box<dyn LyricsSource>> = vec![Box::new(source.clone())];
        let list = candidates(&sources, &track("Song")).await.unwrap();
        assert_eq!(list.len(), 3);
        choose(&source, &library, "v", 3).await.unwrap();
        let chosen = load(&sources, &library, &track("Song")).await.unwrap();
        assert_eq!(chosen.status, Status::Plain);
        assert!(import(&library, "v", "no timestamps").is_err());
        import(&library, "v", "[00:02.00]Mine").unwrap();
        let mine = load(&sources, &library, &track("Song")).await.unwrap();
        assert_eq!(mine.lines[0].text, "Mine");
        set_disabled(&library, "v", true).unwrap();
        let off = load(&sources, &library, &track("Song")).await.unwrap();
        assert_eq!(off.status, Status::Disabled);
        assert!(off.lines.is_empty());
    }
}
