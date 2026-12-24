//! Lyrics from LRCLIB or a `.lrc` file, remembered per video in the Library database.

use async_trait::async_trait;
use serde::{Deserialize, Serialize};

use crate::error::{AppError, Code, Result};
use crate::import::plain;
use crate::library::{LibraryRepo, OtherTake, StoredLyrics};
use crate::model::Track;
use crate::titles::{another_version, differ, same_artist, song_name, OwnTitle};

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
    /// Who has to be named beside these words.
    #[serde(skip)]
    pub credit: Option<String>,
}

/// One question to a source.
#[derive(Clone, Copy)]
pub struct Query<'a> {
    pub video_id: &'a str,
    pub title: &'a str,
    pub artist: &'a str,
    /// The Track's length, 0 when it is not known.
    pub seconds: u32,
}

#[async_trait]
pub trait LyricsSource: Send + Sync {
    async fn search(&self, query: Query<'_>) -> Result<Vec<Record>>;
    /// The record that the user chose for a video.
    async fn get(&self, video_id: &str, id: i64) -> Result<Record>;
    /// Whether another spelling of the title could find more.
    fn by_title(&self) -> bool {
        true
    }
    /// Whether it ever times single words.
    fn has_words(&self) -> bool {
        true
    }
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
    async fn search(&self, query: Query<'_>) -> Result<Vec<Record>> {
        let mut url = endpoint("search");
        url.query_pairs_mut()
            .append_pair("track_name", query.title)
            .append_pair("artist_name", query.artist);
        self.request(url).await
    }

    async fn get(&self, _: &str, id: i64) -> Result<Record> {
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
    pub credit: Option<String>,
    /// The length of the recording these words were written down from, when it is not this one.
    pub other_sec: Option<u32>,
    /// They have times of that recording, which could still be fitted to this one.
    pub fits: bool,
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
    pub credit: Option<String>,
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

/// `mm:ss.xxx`, as `.lrc` writes a time.
pub(crate) fn stamp(ms: i64) -> String {
    let ms = ms.max(0);
    format!("{:02}:{:02}.{:03}", ms / 60_000, ms / 1000 % 60, ms % 1000)
}

/// LRCLIB's word-timed YAML as an enhanced `.lrc`, the one form Kumo stores.
fn enhanced(yaml: &str) -> Option<String> {
    let file: Lyricsfile = serde_yaml_ng::from_str(yaml).ok()?;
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
                    .map(|w| format!("<{}>{}", stamp(w.start_ms), one_line(&w.text)))
                    .collect()
            };
            format!("[{}]{sung}", stamp(l.start_ms))
        })
        .collect();
    (!lines.is_empty()).then(|| lines.join("\n"))
}

fn drift(record: &Record, duration_sec: u32) -> f64 {
    match (duration_sec, record.duration) {
        (0, _) | (_, None) => 0.0,
        (wanted, Some(found)) => (found - f64::from(wanted)).abs(),
    }
}

/// The record to show without asking: synced before plain, timed by the word if it is surely
/// the same recording, then the closest duration.
pub fn pick(records: &[Record], duration_sec: u32) -> Option<Record> {
    let drift = |r: &Record| drift(r, duration_sec);
    records
        .iter()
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
        .cloned()
}

/// The song a title names, or all of it where that is not clear.
pub(crate) fn named(title: &str, artists: &[String]) -> String {
    song_name(title, artists).unwrap_or_else(|| plain(title))
}

/// Another recording of this very song: a music video is often longer than its song. Its words
/// are right here, its times are not.
fn elsewhere(records: &[Record], track: &Track) -> Option<Record> {
    let wanted = named(&track.title, &track.artists);
    let drift = |r: &Record| drift(r, track.duration_sec);
    records
        .iter()
        .filter(|r| !r.instrumental && (filled(&r.synced_lyrics) || filled(&r.plain_lyrics)))
        .filter(|r| drift(r) > MAX_DRIFT_SEC)
        .filter(|r| !wanted.is_empty() && named(&r.track_name, &track.artists) == wanted)
        .filter(|r| same_artist(&track.artists, &r.artist_name))
        .filter(|r| !another_version(&r.track_name, &track.title))
        .min_by(|a, b| {
            let rank = |r: &Record| (!r.has_word_sync, !filled(&r.synced_lyrics), drift(r));
            rank(a)
                .partial_cmp(&rank(b))
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .cloned()
}

/// "Song (Remastered) [Live]" is searched again as "Song".
pub(crate) fn bare_title(title: &str) -> &str {
    title
        .find(['(', '['])
        .map_or(title, |at| title[..at].trim())
}

/// The title, then what is left of it without the notes, until a record of the right length
/// is found.
async fn search(source: &dyn LyricsSource, track: &Track) -> Result<Vec<Record>> {
    let mut titles = vec![track.title.clone()];
    if source.by_title() {
        titles.push(bare_title(&track.title).to_string());
        titles.extend(song_name(&track.title, &track.artists));
    }
    let mut asked: Vec<String> = Vec::new();
    let mut found: Vec<Record> = Vec::new();
    for title in titles {
        let spelled = title.to_lowercase();
        if title.is_empty() || asked.contains(&spelled) {
            continue;
        }
        asked.push(spelled);
        let query = Query {
            video_id: &track.video_id,
            title: &title,
            artist: track
                .artists
                .first()
                .map(String::as_str)
                .unwrap_or_default(),
            seconds: track.duration_sec,
        };
        match source.search(query).await {
            Ok(more) => {
                for record in more {
                    if found.iter().all(|r| r.id != record.id) {
                        found.push(record);
                    }
                }
            }
            Err(e) if found.is_empty() => return Err(e),
            Err(_) => break,
        }
        if pick(&found, track.duration_sec).is_some() {
            break;
        }
    }
    Ok(found)
}

#[derive(Default)]
struct Best {
    /// Of this recording.
    own: Option<Record>,
    /// Of another recording of the song.
    other: Option<Record>,
}

/// The first source with timed words wins, else the first with timed lines, else any words.
/// A source that fails matters only when no other one knows the Track.
async fn best(sources: &[Box<dyn LyricsSource>], track: &Track) -> Result<Best> {
    let rank = |r: &Record| (!r.has_word_sync, !filled(&r.synced_lyrics));
    let better = |new: Option<Record>, old: &mut Option<Record>| {
        if let Some(new) = new {
            if old.as_ref().is_none_or(|old| rank(&new) < rank(old)) {
                *old = Some(new);
            }
        }
    };
    let mut best = Best::default();
    let mut failed = None;
    for source in sources {
        let timed = best.own.as_ref().is_some_and(|r| filled(&r.synced_lyrics));
        if timed && !source.has_words() {
            continue;
        }
        match search(source.as_ref(), track).await {
            Ok(mut found) => {
                // Searches find a song by its Album's name too, when the record's title has it.
                found.retain(|r| !differ(&r.track_name, &track.title, &track.artists));
                better(pick(&found, track.duration_sec), &mut best.own);
                better(elsewhere(&found, track), &mut best.other);
            }
            Err(e) => failed = failed.or(Some(e)),
        }
        if best.own.as_ref().is_some_and(|b| b.has_word_sync) {
            break;
        }
    }
    match failed {
        Some(e) if best.own.is_none() && best.other.is_none() => Err(e),
        _ => Ok(best),
    }
}

fn show(stored: &StoredLyrics) -> Lyrics {
    let other = stored
        .other
        .as_ref()
        .filter(|_| !stored.disabled && !filled(&stored.synced));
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
        credit: stored.credit.clone().filter(|_| !stored.disabled),
        other_sec: other.filter(|o| o.lent).map(|o| o.seconds as u32),
        fits: other.is_some_and(|o| filled(&o.synced) && !o.tried),
    }
}

/// The times of a record: by the word when it has them.
fn times(record: &Record) -> Option<String> {
    record
        .lyricsfile
        .as_deref()
        .filter(|_| record.has_word_sync)
        .and_then(enhanced)
        .filter(|lrc| !parse_lrc(lrc).is_empty())
        .or_else(|| record.synced_lyrics.clone())
}

/// The words of a record without their times.
fn untimed(record: &Record) -> Option<String> {
    if filled(&record.plain_lyrics) {
        return record.plain_lyrics.clone();
    }
    let lines = parse_lrc(&times(record)?);
    let lines: Vec<_> = lines.into_iter().map(|l| l.text).collect();
    Some(lines.join("\n").trim().to_string())
}

/// Puts what was found where [`show`] finds it. Only the words are taken from another recording;
/// its times are kept aside until they are fitted to this one.
fn settle(stored: &mut StoredLyrics, best: Best) {
    let other = best.other.map(|record| {
        let take = OtherTake {
            seconds: record.duration.unwrap_or_default(),
            synced: times(&record).filter(|lrc| !parse_lrc(lrc).is_empty()),
            title: None,
            lent: false,
            tried: false,
        };
        (record, take)
    });
    match (best.own, other) {
        (Some(own), other) => {
            let bare = !own.instrumental && !filled(&own.synced_lyrics);
            keep(stored, own);
            stored.other = other
                .map(|(_, take)| take)
                .filter(|take| bare && take.synced.is_some());
        }
        (None, Some((record, take))) => {
            stored.plain = untimed(&record);
            stored.credit = record.credit;
            stored.other = Some(OtherTake { lent: true, ..take });
        }
        (None, None) => {}
    }
}

fn keep(stored: &mut StoredLyrics, record: Record) {
    stored.synced = times(&record);
    stored.plain = record.plain_lyrics;
    stored.instrumental = record.instrumental;
    stored.credit = record.credit;
    stored.other = None;
}

/// [`parse_lrc`] the other way round.
fn to_lrc(lines: &[Line]) -> String {
    let line = |line: &Line| {
        let sung = if line.words.is_empty() {
            // The space keeps a bracket in the words from being taken for a tag.
            format!(" {}", line.text)
        } else {
            let word = |w: &Word| format!("<{}>{}", stamp(w.time_ms), w.text);
            line.words.iter().map(word).collect()
        };
        match line.voice {
            Voice::Background => format!("[bg:{sung}]"),
            Voice::Second => format!("[{}]v2:{sung}", stamp(line.time_ms)),
            Voice::Lead => format!("[{}]{sung}", stamp(line.time_ms)),
        }
    };
    lines.iter().map(line).collect::<Vec<_>>().join("\n")
}

/// The times of another recording that wait to be fitted to this one.
pub fn unfitted(library: &LibraryRepo, video_id: &str) -> Result<Option<OtherTake>> {
    let stored = library.lyrics(video_id)?.unwrap_or_default();
    let open = !stored.disabled && !filled(&stored.synced);
    Ok(stored
        .other
        .filter(|take| open && !take.tried && filled(&take.synced)))
}

/// Keeps what came of fitting `take`: the lines at their new times, or that it was not sure.
/// Does nothing if the user put other lyrics there meanwhile.
pub fn fitted(
    library: &LibraryRepo,
    video_id: &str,
    take: &OtherTake,
    lines: Option<&[Line]>,
) -> Result<bool> {
    if unfitted(library, video_id)?.as_ref() != Some(take) {
        return Ok(false);
    }
    update(library, video_id, |stored| match lines {
        Some(lines) => {
            stored.synced = Some(to_lrc(lines));
            stored.offset_ms = 0;
            stored.credit = None;
            stored.other = None;
        }
        None => {
            stored.other = Some(OtherTake {
                tried: true,
                ..take.clone()
            })
        }
    })?;
    Ok(lines.is_some())
}

fn has_content(s: &StoredLyrics) -> bool {
    s.instrumental || filled(&s.synced) || filled(&s.plain)
}

/// The saved lyrics, else the best match from the source. "Nothing found" is not saved,
/// so a later visit asks again.
pub async fn load(
    sources: &[Box<dyn LyricsSource>],
    own_title: &dyn OwnTitle,
    library: &LibraryRepo,
    track: &Track,
) -> Result<Lyrics> {
    let mut stored = library.lyrics(&track.video_id)?.unwrap_or_default();
    if stored.disabled || has_content(&stored) {
        return Ok(show(&stored));
    }
    let mut found = best(sources, track).await?;
    let timed = |r: &Record| r.instrumental || filled(&r.synced_lyrics);
    let mut title = None;
    if !found.own.as_ref().is_some_and(timed) {
        // Before lending the words of a song, make sure that it is the one in the video.
        let said = own_title.title(&track.video_id).await.unwrap_or_else(|e| {
            tracing::warn!("title of a video: {e}");
            None
        });
        title = said.filter(|said| differ(said, &track.title, &track.artists));
    }
    if let Some(title) = &title {
        let named = Track {
            title: title.clone(),
            ..track.clone()
        };
        let right = best(sources, &named).await?;
        found = Best {
            own: right.own.or(found.own),
            other: right.other,
        };
    }
    settle(&mut stored, found);
    if let Some(other) = &mut stored.other {
        other.title = title;
    }
    if has_content(&stored) {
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
            credit: r.credit,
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
    let record = source.get(video_id, id).await?;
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
        s.credit = None;
        s.other = None;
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
        async fn search(&self, query: Query<'_>) -> Result<Vec<Record>> {
            self.0.fetch_add(1, Ordering::SeqCst);
            if query.title.contains('(') {
                return Ok(Vec::new());
            }
            Ok(serde_json::from_str(FIXTURE).unwrap())
        }

        async fn get(&self, _: &str, id: i64) -> Result<Record> {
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
        assert_eq!(pick(&all, 200).unwrap().id, 2);
        all.push(worded(201.9));
        let best = pick(&all, 200).unwrap();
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
        async fn search(&self, _: Query<'_>) -> Result<Vec<Record>> {
            self.0
                .clone()
                .ok_or_else(|| AppError::new(Code::Network, "down"))
        }

        async fn get(&self, _: &str, _: i64) -> Result<Record> {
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
        let id = |b: Best| b.own.map(|r| r.id);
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
        let first = load(&sources, &Untitled, &library, &track("Song (Live)"))
            .await
            .unwrap();
        assert_eq!(first.status, Status::Synced);
        assert_eq!(first.lines[0].text, "Right one");
        assert_eq!(source.0.load(Ordering::SeqCst), 2);
        set_offset(&library, "v", 500).unwrap();
        let again = load(&sources, &Untitled, &library, &track("Song (Live)"))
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
        let chosen = load(&sources, &Untitled, &library, &track("Song"))
            .await
            .unwrap();
        assert_eq!(chosen.status, Status::Plain);
        assert!(import(&library, "v", "no timestamps").is_err());
        import(&library, "v", "[00:02.00]Mine").unwrap();
        let mine = load(&sources, &Untitled, &library, &track("Song"))
            .await
            .unwrap();
        assert_eq!(mine.lines[0].text, "Mine");
        set_disabled(&library, "v", true).unwrap();
        let off = load(&sources, &Untitled, &library, &track("Song"))
            .await
            .unwrap();
        assert_eq!(off.status, Status::Disabled);
        assert!(off.lines.is_empty());
    }

    /// LRCLIB's records of the song on 2026-12-24, with their own names, lengths and times.
    /// The words are made up.
    const MUSIC_VIDEO: &str = include_str!("../tests/fixtures/lrclib/music-video.json");

    /// Knows of no video what it is called.
    struct Untitled;

    #[async_trait]
    impl OwnTitle for Untitled {
        async fn title(&self, _: &str) -> Result<Option<String>> {
            Ok(None)
        }
    }

    /// Calls every video this.
    struct Titled(&'static str);

    #[async_trait]
    impl OwnTitle for Titled {
        async fn title(&self, _: &str) -> Result<Option<String>> {
            Ok(Some(self.0.into()))
        }
    }

    /// YouTube Music calls FNbT75NoaAI "TAM THÁI TỬ", which it is not.
    #[tokio::test]
    async fn a_video_with_the_name_of_another_song_does_not_get_its_words() {
        let (_dir, library) = repo();
        let records: Vec<Record> = serde_json::from_str(MUSIC_VIDEO).unwrap();
        let mut right = records[0].clone();
        right.track_name = "HOA TRONG ĐÁ".into();
        right.duration = Some(210.0);
        let song = video("TAM THÁI TỬ", 298);
        let said = Titled(
            "JACK - J97 | HOA TRONG ĐÁ | Official Music Video - Album TAM THÁI TỬ - Track No.1",
        );
        let shown = load(&known(records.clone()), &said, &library, &song)
            .await
            .unwrap();
        assert_eq!(shown.status, Status::None);
        let sources: Vec<Box<dyn LyricsSource>> = vec![
            Box::new(Spelled("tam thái tử", records.clone())),
            Box::new(Spelled("hoa trong đá", vec![right])),
        ];
        let shown = load(&sources, &said, &library, &song).await.unwrap();
        assert_eq!((shown.status, shown.other_sec), (Status::Plain, Some(210)));
        let take = unfitted(&library, "v").unwrap().unwrap();
        assert_eq!(take.title.as_deref(), Some(said.0));
        // The same song under a longer title is no reason to doubt.
        library.save_lyrics("v", &StoredLyrics::default()).unwrap();
        let said = Titled("Jack - J97 | Tam Thai Tu | Official MV");
        let shown = load(&known(records), &said, &library, &song).await.unwrap();
        assert_eq!(shown.other_sec, Some(227));
        assert_eq!(unfitted(&library, "v").unwrap().unwrap().title, None);
    }

    /// Knows songs by one spelling of the title.
    struct Spelled(&'static str, Vec<Record>);

    #[async_trait]
    impl LyricsSource for Spelled {
        async fn search(&self, query: Query<'_>) -> Result<Vec<Record>> {
            let same = query.title.to_lowercase() == self.0;
            Ok(if same { self.1.clone() } else { Vec::new() })
        }

        async fn get(&self, _: &str, id: i64) -> Result<Record> {
            let found = self.1.iter().find(|r| r.id == id).cloned();
            found.ok_or_else(|| AppError::new(Code::NotFound, "gone"))
        }
    }

    fn video(title: &str, seconds: u32) -> Track {
        Track {
            artists: vec!["Jack - J97".into()],
            duration_sec: seconds,
            ..track(title)
        }
    }

    fn known(records: Vec<Record>) -> Vec<Box<dyn LyricsSource>> {
        vec![Box::new(Spelled("tam thái tử", records))]
    }

    #[tokio::test]
    async fn a_music_video_has_the_words_of_its_song_without_times() {
        let (_dir, library) = repo();
        let records: Vec<Record> = serde_json::from_str(MUSIC_VIDEO).unwrap();
        for title in [
            "TAM THÁI TỬ",
            "JACK - J97 | TAM THÁI TỬ | Album TAM THÁI TỬ - Track No.11",
        ] {
            library.save_lyrics("v", &StoredLyrics::default()).unwrap();
            let shown = load(
                &known(records.clone()),
                &Untitled,
                &library,
                &video(title, 298),
            )
            .await
            .unwrap();
            assert_eq!(shown.status, Status::Plain, "{title}");
            assert!(shown.lines.is_empty());
            assert!(shown.plain.unwrap().starts_with("Dòng 1\nDòng 2"));
            assert_eq!((shown.other_sec, shown.fits), (Some(227), true));
            let kept = library.lyrics("v").unwrap().unwrap().other.unwrap();
            assert_eq!(kept.seconds, 227.0);
            let lines = parse_lrc(kept.synced.as_deref().unwrap());
            assert_eq!(lines[0].time_ms, 23_140);
            assert_eq!(lines[0].words[1].time_ms, 23_506);
        }
        // The song itself still runs along.
        let song = best(&known(records.clone()), &video("TAM THÁI TỬ", 226))
            .await
            .unwrap();
        assert_eq!(song.own.unwrap().id, 38586479);
        // Not the song whose record names the Album, even at its length.
        for seconds in [194, 298] {
            let others = vec![records[2].clone()];
            let found = best(&known(others), &video("TAM THÁI TỬ", seconds))
                .await
                .unwrap();
            assert!(found.own.is_none() && found.other.is_none());
        }
    }

    #[test]
    fn lines_are_written_as_they_are_read() {
        let text = "[00:01.000]v2:<00:01.100>One <00:01.600>two\n[bg:<00:02.100>(ooh)]\n\
                    [00:03.000] [Chorus] three\n[00:04.000]";
        let lines = parse_lrc(text);
        assert_eq!(lines.len(), 4);
        assert_eq!(lines[2].text, "[Chorus] three");
        assert_eq!(parse_lrc(&to_lrc(&lines)), lines);
    }

    #[tokio::test]
    async fn what_was_fitted_is_kept_unless_the_user_was_faster() {
        let (_dir, library) = repo();
        let records: Vec<Record> = serde_json::from_str(MUSIC_VIDEO).unwrap();
        let song = video("TAM THÁI TỬ", 298);
        let sources = known(records);
        load(&sources, &Untitled, &library, &song).await.unwrap();
        let take = unfitted(&library, "v").unwrap().unwrap();
        let mut lines = parse_lrc(take.synced.as_deref().unwrap());

        // Not sure: the words stay, and it is not tried again.
        assert!(!fitted(&library, "v", &take, None).unwrap());
        assert_eq!(unfitted(&library, "v").unwrap(), None);
        let shown = load(&sources, &Untitled, &library, &song).await.unwrap();
        assert_eq!((shown.status, shown.fits), (Status::Plain, false));
        assert_eq!(shown.other_sec, Some(227));

        library.save_lyrics("v", &StoredLyrics::default()).unwrap();
        load(&sources, &Untitled, &library, &song).await.unwrap();
        lines[0].time_ms += 30_000;
        assert!(fitted(&library, "v", &take, Some(&lines)).unwrap());
        let shown = load(&sources, &Untitled, &library, &song).await.unwrap();
        assert_eq!((shown.status, shown.other_sec), (Status::Synced, None));
        assert!(shown.lines.iter().any(|l| l.time_ms == 53_140));

        import(&library, "v", "[00:02.00]Mine").unwrap();
        assert!(!fitted(&library, "v", &take, Some(&lines)).unwrap());
        let mine = load(&sources, &Untitled, &library, &song).await.unwrap();
        assert_eq!(mine.lines[0].text, "Mine");
    }

    #[test]
    fn only_the_same_song_by_the_same_artist_lends_its_words() {
        let song = video("Tam Thái Tử", 298);
        let record: Vec<Record> = serde_json::from_str(MUSIC_VIDEO).unwrap();
        let with = |title: &str, artist: &str| {
            let mut r = record[0].clone();
            r.track_name = title.into();
            r.artist_name = artist.into();
            elsewhere(&[r], &song).is_some()
        };
        assert!(with("Tam Thái Tử", "J97"));
        assert!(with("TAM THÁI TỬ (Official Audio)", "Jack - J97"));
        for (title, artist) in [
            ("Tam Thái Tử (Live)", "Jack - J97"),
            ("Tam Thái Tử - Remix", "Jack - J97"),
            ("Tam Thái Tử (Cover)", "Jack - J97"),
            ("Tam Thái Tử", "Somebody"),
            ("Tam Thái", "Jack - J97"),
        ] {
            assert!(!with(title, artist), "{title}, {artist}");
        }
    }

    #[tokio::test]
    async fn untimed_words_of_this_recording_come_before_those_of_another() {
        let (_dir, library) = repo();
        let mut records: Vec<Record> = serde_json::from_str(MUSIC_VIDEO).unwrap();
        let mut own = records[1].clone();
        own.id = 1;
        own.duration = Some(297.0);
        own.synced_lyrics = None;
        own.plain_lyrics = Some("Own words".into());
        records.push(own);
        let sources = known(records);
        let song = video("TAM THÁI TỬ", 298);
        let shown = load(&sources, &Untitled, &library, &song).await.unwrap();
        assert_eq!(shown.plain.as_deref(), Some("Own words"));
        assert_eq!((shown.other_sec, shown.fits), (None, true));
        // What the user puts in its place is theirs, with nothing left to fit.
        import(&library, "v", "[00:02.00]Mine").unwrap();
        assert_eq!(library.lyrics("v").unwrap().unwrap().other, None);
        let mine = load(&sources, &Untitled, &library, &song).await.unwrap();
        assert_eq!((mine.status, mine.fits), (Status::Synced, false));
        choose(sources[0].as_ref(), &library, "v", 38412193)
            .await
            .unwrap();
        assert_eq!(library.lyrics("v").unwrap().unwrap().other, None);
    }

    /// Never timed by the word, like YouTube Music.
    struct LinesOnly(Vec<Record>, Arc<AtomicUsize>);

    #[async_trait]
    impl LyricsSource for LinesOnly {
        async fn search(&self, _: Query<'_>) -> Result<Vec<Record>> {
            self.1.fetch_add(1, Ordering::SeqCst);
            Ok(self.0.clone())
        }

        async fn get(&self, _: &str, _: i64) -> Result<Record> {
            Err(AppError::new(Code::NotFound, "gone"))
        }

        fn by_title(&self) -> bool {
            false
        }

        fn has_words(&self) -> bool {
            false
        }
    }

    #[tokio::test]
    async fn youtube_music_is_asked_only_where_times_are_missing() {
        let all: Vec<Record> = serde_json::from_str(FIXTURE).unwrap();
        let asked = Arc::new(AtomicUsize::new(0));
        let theirs = |synced: Option<&str>| {
            let mut r = all[1].clone();
            r.id = 0;
            r.synced_lyrics = synced.map(str::to_string);
            r.plain_lyrics = Some("Theirs".into());
            r.credit = Some("LyricFind".into());
            Box::new(LinesOnly(vec![r], asked.clone())) as Box<dyn LyricsSource>
        };
        let fixed = |records| Box::new(Fixed(records)) as Box<dyn LyricsSource>;
        let song = track("Song (Official Video)");
        let id = |b: Best| b.own.map(|r| r.id);

        // LRCLIB has lines that fit.
        let sources = [fixed(Some(all.clone())), theirs(Some("[00:01.00]Theirs"))];
        assert_eq!(id(best(&sources, &song).await.unwrap()), Some(2));
        assert_eq!(asked.load(Ordering::SeqCst), 0);
        // It has words only, or nothing, or does not answer. One question each time.
        let only_words = Some(vec![all[2].clone()]);
        for (n, lrclib) in [only_words, Some(vec![]), None].into_iter().enumerate() {
            let sources = [fixed(lrclib), theirs(Some("[00:01.00]Theirs"))];
            assert_eq!(id(best(&sources, &song).await.unwrap()), Some(0));
            assert_eq!(asked.load(Ordering::SeqCst), n + 1);
        }
        // Its words without times give way to anybody's times.
        let sources = [theirs(None), fixed(Some(all.clone()))];
        assert_eq!(id(best(&sources, &song).await.unwrap()), Some(2));

        let (_dir, library) = repo();
        let shown = load(&[theirs(None)], &Untitled, &library, &song)
            .await
            .unwrap();
        assert_eq!(shown.credit.as_deref(), Some("LyricFind"));
        import(&library, "v", "[00:02.00]Mine").unwrap();
        let mine = load(&[theirs(None)], &Untitled, &library, &song)
            .await
            .unwrap();
        assert_eq!(mine.credit, None);
    }
}
