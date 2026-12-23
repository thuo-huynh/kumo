//! Listens from before Kumo, out of the files Spotify, Last.fm and ListenBrainz give their
//! users. Such a file names a song, not a video: a song Kumo does not know yet gets an id
//! made of its name (`heard:`), and is looked for in the Catalog when it is first played.

use std::collections::{HashMap, HashSet};
use std::io::{Read, Seek};
use std::path::PathBuf;

use chrono::{DateTime, NaiveDateTime};
use rusqlite::params;
use serde::Serialize;
use serde_json::Value;
use sha1::{Digest, Sha1};

use crate::error::{AppError, Code, Result};
use crate::history::counts;
use crate::import::{judge, rows, video_in, Item, Songs};
use crate::library::{track_from, LibraryRepo};
use crate::model::{AlbumRef, Track};

/// One file, or one entry of a zip. The largest a service gives out is around 12 MB.
const MAX_BYTES: u64 = 256 * 1024 * 1024;
/// Two services may disagree by up to this on when one listen started: some only keep the
/// minute.
const SAME_MS: i64 = 60_000;
/// Of a song whose length is not known, this much has to be heard to count.
const HEARD_SEC: u32 = 30;

#[derive(Debug, Clone, PartialEq, Default)]
struct Heard {
    title: String,
    artist: String,
    album: Option<String>,
    video_id: Option<String>,
    started_at: i64,
    listened_sec: u32,
    /// Zero when the file does not say.
    duration_sec: u32,
    /// The service had already counted it.
    scrobbled: bool,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize)]
pub struct Outcome {
    pub added: usize,
    /// Those the history had already.
    pub known: usize,
    /// Files, in the zip too, that are not a listening history.
    pub skipped: Vec<String>,
}

fn invalid(message: &str) -> AppError {
    AppError::new(Code::InvalidInput, message)
}

fn text(value: &Value) -> Option<String> {
    let text = value.as_str()?.trim();
    (!text.is_empty()).then(|| text.to_string())
}

fn number(value: &Value) -> Option<i64> {
    value.as_i64().or_else(|| value.as_str()?.parse().ok())
}

fn clock(value: &str) -> Option<i64> {
    const SHAPES: &[&str] = &[
        "%Y-%m-%d %H:%M",
        "%Y-%m-%d %H:%M:%S",
        "%d %b %Y %H:%M",
        "%d %b %Y, %H:%M",
    ];
    if let Ok(at) = DateTime::parse_from_rfc3339(value) {
        return Some(at.timestamp_millis());
    }
    SHAPES
        .iter()
        .find_map(|shape| NaiveDateTime::parse_from_str(value.trim(), shape).ok())
        .map(|at| at.and_utc().timestamp_millis())
}

fn sec(ms: i64) -> u32 {
    u32::try_from(ms.max(0) / 1000).unwrap_or(u32::MAX)
}

/// Spotify's two exports, both of which name the moment a listen ended.
fn spotify(entry: &Value) -> Option<Heard> {
    let (title, artist, album, ended, ms) = if entry.get("ts").is_some() {
        (
            text(&entry["master_metadata_track_name"])?,
            text(&entry["master_metadata_album_artist_name"])?,
            text(&entry["master_metadata_album_album_name"]),
            clock(entry["ts"].as_str()?)?,
            number(&entry["ms_played"])?,
        )
    } else {
        (
            text(&entry["trackName"])?,
            text(&entry["artistName"])?,
            None,
            clock(entry["endTime"].as_str()?)?,
            number(&entry["msPlayed"])?,
        )
    };
    Some(Heard {
        title,
        artist,
        album,
        started_at: ended - ms.max(0),
        listened_sec: sec(ms),
        ..Heard::default()
    })
}

fn listenbrainz(entry: &Value) -> Option<Heard> {
    let song = &entry["track_metadata"];
    let more = &song["additional_info"];
    let duration_sec = number(&more["duration_ms"])
        .map(sec)
        .or_else(|| number(&more["duration"]).and_then(|s| u32::try_from(s).ok()))
        .unwrap_or(0);
    Some(Heard {
        title: text(&song["track_name"])?,
        artist: text(&song["artist_name"])?,
        album: text(&song["release_name"]),
        video_id: more["origin_url"].as_str().and_then(video_in),
        started_at: number(&entry["listened_at"])? * 1000,
        listened_sec: duration_sec,
        duration_sec,
        scrobbled: true,
    })
}

/// As Last.fm's own interface answers, which export tools write down as it is.
fn lastfm(entry: &Value) -> Option<Heard> {
    let name = |v: &Value| text(&v["#text"]).or_else(|| text(&v["name"]));
    Some(Heard {
        title: text(&entry["name"])?,
        artist: name(&entry["artist"])?,
        album: name(&entry["album"]),
        started_at: number(&entry["date"]["uts"])? * 1000,
        scrobbled: true,
        ..Heard::default()
    })
}

/// Entries may be in lists of lists: a list for each page the tool asked for.
fn entries(value: &Value, into: &mut Vec<Heard>) {
    match value {
        Value::Array(all) => all.iter().for_each(|v| entries(v, into)),
        entry => into.extend(
            spotify(entry)
                .or_else(|| listenbrainz(entry))
                .or_else(|| lastfm(entry)),
        ),
    }
}

/// The CSV files made by the export tools for Last.fm, with headings or without.
fn from_csv(content: &str) -> Vec<Heard> {
    let rows = rows(content);
    let Some(first) = rows.first() else {
        return Vec::new();
    };
    let head: Vec<String> = first.iter().map(|h| h.trim().to_lowercase()).collect();
    let column = |names: &[&str]| names.iter().find_map(|n| head.iter().position(|h| h == n));
    let named = column(&["artist"]).zip(column(&["track", "title", "name"]));
    let (artist, title, album, time) = match named {
        Some((artist, title)) => (
            artist,
            title,
            column(&["album"]),
            column(&["uts", "timestamp", "utc_time", "date"]),
        ),
        // `lastfm-to-csv` writes artist, album, title, time.
        None => (0, 2, Some(1), Some(3)),
    };
    rows.iter()
        .skip(usize::from(named.is_some()))
        .filter_map(|row| {
            let get = |at: usize| row.get(at).map(|c| c.trim()).filter(|c| !c.is_empty());
            let time = get(time?)?;
            Some(Heard {
                title: get(title)?.to_string(),
                artist: get(artist)?.to_string(),
                album: album.and_then(get).map(String::from),
                started_at: match time.parse::<i64>() {
                    Ok(uts) => uts * 1000,
                    Err(_) => clock(time)?,
                },
                scrobbled: true,
                ..Heard::default()
            })
        })
        .collect()
}

fn parse(name: &str, content: &str) -> Vec<Heard> {
    let content = content.trim_start_matches('\u{feff}');
    let mut all = Vec::new();
    if name.to_lowercase().ends_with(".csv") {
        all = from_csv(content);
    } else if let Ok(value) = serde_json::from_str::<Value>(content) {
        entries(&value, &mut all);
    } else {
        // One listen on each line, as ListenBrainz writes them.
        for line in content.lines() {
            if let Ok(value) = serde_json::from_str(line) {
                entries(&value, &mut all);
            }
        }
    }
    // A time from before there was any of this is a player's clock that was not set.
    all.retain(|h| h.started_at > 946_684_800_000);
    all
}

fn readable(name: &str) -> bool {
    let name = name.to_lowercase();
    [".json", ".jsonl", ".csv"]
        .iter()
        .any(|e| name.ends_with(e))
}

pub(crate) fn content(source: impl Read, name: &str) -> Result<String> {
    let mut bytes = Vec::new();
    source.take(MAX_BYTES + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err(invalid(&format!("{name} is too large")));
    }
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

fn from_zip(file: impl Read + Seek, outcome: &mut Outcome) -> Result<Vec<Heard>> {
    let broken = |_| invalid("This zip cannot be read");
    let mut zip = zip::ZipArchive::new(file).map_err(broken)?;
    let mut all = Vec::new();
    for index in 0..zip.len() {
        let entry = zip.by_index(index).map_err(broken)?;
        let name = entry.name().map_err(broken)?.into_owned();
        if !readable(&name) {
            continue;
        }
        let found = parse(&name, &content(entry, &name)?);
        if found.is_empty() {
            outcome.skipped.push(name);
        }
        all.extend(found);
    }
    Ok(all)
}

/// Tells one song from another by name alone: "(Live)" is another recording.
fn key(title: &str, artist: &str) -> String {
    let plain = |value: &str| {
        value
            .to_lowercase()
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .collect::<Vec<_>>()
            .join(" ")
    };
    format!("{}\u{1f}{}", plain(title), plain(artist))
}

fn id_for(key: &str) -> String {
    let digest = Sha1::digest(key.as_bytes());
    let hex: String = digest[..10].iter().map(|b| format!("{b:02x}")).collect();
    format!("heard:{hex}")
}

impl LibraryRepo {
    /// Every Track Kumo has the name of, those it plays itself before those only heard of.
    fn named_tracks(&self) -> Result<HashMap<String, Track>> {
        let db = self.db();
        let mut known = HashMap::new();
        for table in ["tracks", "history_tracks"] {
            let mut statement = db.prepare(&format!("SELECT * FROM {table}"))?;
            for track in statement.query_map([], track_from)? {
                let track = track?;
                let first = track.artists.first().map_or("", String::as_str);
                let key = key(&track.title, first);
                let better = known.get(&key).is_none_or(|old: &Track| {
                    old.video_id.starts_with("heard:") && !track.video_id.starts_with("heard:")
                });
                if better {
                    known.insert(key, track);
                }
            }
        }
        Ok(known)
    }

    fn add_heard(&self, mut all: Vec<Heard>, outcome: &mut Outcome) -> Result<()> {
        let known = self.named_tracks()?;
        // When each song was heard, whatever id it has: the same file may be read again
        // after Kumo has learned which video a song is.
        let mut when: HashMap<String, Vec<i64>> = HashMap::new();
        for listen in self.listens(None, None)? {
            let first = listen.track.artists.first().map_or("", String::as_str);
            let key = key(&listen.track.title, first);
            when.entry(key).or_default().push(listen.started_at);
        }
        // Spotify does not say how long a song is; the longest listen comes close.
        let mut longest: HashMap<String, u32> = HashMap::new();
        for heard in &all {
            let longest = longest.entry(key(&heard.title, &heard.artist)).or_default();
            *longest = (*longest).max(heard.duration_sec).max(heard.listened_sec);
        }
        all.sort_by_key(|h| h.started_at);

        let mut db = self.db();
        let tx = db.transaction()?;
        {
            let mut track_in = tx.prepare(
                "INSERT OR IGNORE INTO history_tracks VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            )?;
            let mut play_in =
                tx.prepare("INSERT OR IGNORE INTO plays VALUES (?1, ?2, ?3, ?4, ?5)")?;
            let mut written = HashSet::new();
            for heard in all {
                let key = key(&heard.title, &heard.artist);
                let times = when.entry(key.clone()).or_default();
                let at = times.partition_point(|t| *t < heard.started_at - SAME_MS);
                if times
                    .get(at)
                    .is_some_and(|t| *t < heard.started_at + SAME_MS)
                {
                    outcome.known += 1;
                    continue;
                }
                times.insert(
                    times.partition_point(|t| *t < heard.started_at),
                    heard.started_at,
                );
                let longest = longest[&key];
                let track = known.get(&key).cloned().unwrap_or_else(|| Track {
                    video_id: heard.video_id.clone().unwrap_or_else(|| id_for(&key)),
                    title: heard.title.clone(),
                    artists: vec![heard.artist.clone()],
                    artist_id: None,
                    album: heard.album.clone().map(|title| AlbumRef {
                        browse_id: None,
                        title,
                    }),
                    duration_sec: longest,
                    thumbnail_url: None,
                    explicit: false,
                });
                let counted = heard.scrobbled
                    || match known.get(&key).map_or(0, |t| t.duration_sec) {
                        0 => heard.listened_sec >= HEARD_SEC && counts(heard.listened_sec, longest),
                        length => counts(heard.listened_sec, length),
                    };
                if written.insert(track.video_id.clone()) {
                    track_in.execute(params![
                        track.video_id,
                        track.title,
                        serde_json::to_string(&track.artists).unwrap_or_else(|_| "[]".into()),
                        track.artist_id,
                        track.album.as_ref().and_then(|a| a.browse_id.clone()),
                        track.album.as_ref().map(|a| a.title.clone()),
                        track.duration_sec,
                        track.thumbnail_url,
                        track.explicit
                    ])?;
                }
                outcome.added += play_in.execute(params![
                    heard.started_at,
                    track.video_id,
                    heard.listened_sec,
                    counted,
                    counted
                ])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// Reads exported histories into the history. Nothing of it is scrobbled: a scrobble
    /// starts only from what Kumo itself plays.
    pub fn import_history(&self, files: &[PathBuf]) -> Result<Outcome> {
        let mut outcome = Outcome::default();
        let mut all = Vec::new();
        for path in files {
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let file = std::fs::File::open(path)?;
            if name.to_lowercase().ends_with(".zip") {
                all.extend(from_zip(std::io::BufReader::new(file), &mut outcome)?);
                continue;
            }
            let found = parse(&name, &content(file, &name)?);
            if found.is_empty() {
                outcome.skipped.push(name);
            }
            all.extend(found);
        }
        if all.is_empty() {
            return Err(invalid("No listens in these files"));
        }
        self.add_heard(all, &mut outcome)?;
        Ok(outcome)
    }

    fn heard_track(&self, id: &str) -> Result<Track> {
        let db = self.db();
        db.query_row(
            "SELECT * FROM (SELECT * FROM tracks UNION ALL SELECT * FROM history_tracks)
             WHERE video_id = ?1 LIMIT 1",
            [id],
            track_from,
        )
        .map_err(|_| AppError::new(Code::NotFound, "Kumo does not know this song"))
    }
}

/// The video that plays a song known only by name; found once, then remembered.
pub async fn video_for(library: &LibraryRepo, songs: &dyn Songs, id: &str) -> Result<String> {
    let known = library.source_of(id)?;
    if known != id {
        return Ok(known);
    }
    let track = library.heard_track(id)?;
    let item = Item {
        title: track.title,
        artists: track.artists,
        ..Item::default()
    };
    let query = format!("{} {}", item.title, item.artists.join(" "));
    let found = songs.songs(query.trim()).await?;
    let best = found
        .iter()
        .map(|t| (judge(&item, t), t))
        .filter(|((_, plausible, _), _)| *plausible)
        // The first of the best: the Catalog's own order settles a tie.
        .reduce(|best, next| if next.0 .2 > best.0 .2 { next } else { best })
        .ok_or_else(|| AppError::new(Code::NotFound, "The Catalog does not have this song"))?;
    library.set_source(id, Some(&best.1.video_id))?;
    Ok(best.1.video_id.clone())
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use async_trait::async_trait;

    use super::*;
    use crate::history::tests::{repo, track};
    use crate::history::{History, Play};

    const EXTENDED: &str = r#"[
        {"ts":"2024-01-01T10:03:20Z","ms_played":200000,"master_metadata_track_name":"Rain",
         "master_metadata_album_artist_name":"Ana","master_metadata_album_album_name":"Wet"},
        {"ts":"2024-01-02T10:00:10Z","ms_played":10000,"master_metadata_track_name":"Rain",
         "master_metadata_album_artist_name":"Ana","master_metadata_album_album_name":"Wet"},
        {"ts":"2024-01-02T11:00:00Z","ms_played":900000,"master_metadata_track_name":null,
         "episode_name":"A talk"}]"#;
    const JAN_1: i64 = 1_704_103_200_000; // 2024-01-01 10:00 UTC

    fn write(dir: &tempfile::TempDir, name: &str, content: &[u8]) -> PathBuf {
        let path = dir.path().join(name);
        std::fs::write(&path, content).unwrap();
        path
    }

    #[test]
    fn a_spotify_history_is_read_once_at_its_own_times() {
        let (dir, repo) = repo();
        let file = write(
            &dir,
            "Streaming_History_Audio_2024_0.json",
            EXTENDED.as_bytes(),
        );
        let first = repo.import_history(std::slice::from_ref(&file)).unwrap();
        assert_eq!((first.added, first.known), (2, 0));
        let listens = repo.listens(None, None).unwrap();
        // The file says when it ended.
        assert_eq!(listens[0].started_at, JAN_1);
        assert_eq!(listens[0].track.title, "Rain");
        assert_eq!(listens[0].track.duration_sec, 200);
        assert_eq!((listens[0].counted, listens[1].counted), (true, false));

        let again = repo.import_history(&[file]).unwrap();
        assert_eq!((again.added, again.known), (0, 2));
        // The smaller export has the same listen, to the minute.
        let small = br#"[{"endTime":"2024-01-01 10:03","artistName":"Ana","trackName":"Rain","msPlayed":200000}]"#;
        let small = write(&dir, "StreamingHistory_music_0.json", small);
        assert_eq!(repo.import_history(&[small]).unwrap().known, 1);
        assert!(
            repo.scrobbles_waiting(crate::scrobble::Name::LastFm)
                .unwrap()
                == 0
        );
    }

    #[test]
    fn takes_on_the_track_kumo_already_has() {
        let (dir, repo) = repo();
        let mine = Track {
            title: "Rain".into(),
            ..track("yt", "Ana")
        };
        let play = Play {
            track: mine,
            started_at: JAN_1 + 30_000,
            listened_sec: 200,
            finished: true,
        };
        History::default().record(&repo, &play).unwrap();
        let file = write(&dir, "a.json", EXTENDED.as_bytes());
        let outcome = repo.import_history(&[file]).unwrap();
        assert_eq!((outcome.added, outcome.known), (1, 1));
        let listens = repo.listens(None, None).unwrap();
        assert!(listens.iter().all(|l| l.track.video_id == "yt"));
    }

    #[test]
    fn reads_listenbrainz_and_lastfm_and_zips() {
        let line =
            r#"{"listened_at":1704103200,"track_metadata":{"artist_name":"Ana","track_name":"Rain",
            "release_name":"Wet","additional_info":{"duration_ms":201000,
            "origin_url":"https://music.youtube.com/watch?v=abc-1"}}}"#
                .replace('\n', " ");
        let heard = parse("listens/2024/1.jsonl", &format!("{line}\n{line}\n"));
        assert_eq!(heard.len(), 2);
        assert_eq!(heard[0].video_id.as_deref(), Some("abc-1"));
        assert_eq!((heard[0].started_at, heard[0].duration_sec), (JAN_1, 201));

        let api = r##"[[{"artist":{"#text":"Ana"},"album":{"#text":"Wet"},"name":"Rain",
            "date":{"uts":"1704103200","#text":"01 Jan 2024, 10:00"}},
            {"artist":{"#text":"Ana"},"name":"Now","@attr":{"nowplaying":"true"}}]]"##;
        assert_eq!(parse("lastfm.json", api).len(), 1);
        let headed = "uts,utc_time,artist,artist_mbid,album,album_mbid,track,track_mbid\n\"1704103200\",\"01 Jan 2024, 10:00\",\"Ana\",\"\",\"Wet\",\"\",\"Rain\",\"\"\n";
        let bare = "Ana,Wet,Rain,01 Jan 2024 10:00\n";
        let expected = Heard {
            title: "Rain".into(),
            artist: "Ana".into(),
            album: Some("Wet".into()),
            started_at: JAN_1,
            scrobbled: true,
            ..Heard::default()
        };
        assert_eq!(parse("a.csv", headed), std::slice::from_ref(&expected));
        assert_eq!(parse("a.csv", bare), [expected]);

        let (dir, repo) = repo();
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let options = zip::write::SimpleFileOptions::default();
        for (name, content) in [
            ("listens/2024/1.jsonl", line.as_str()),
            ("user.json", r#"{"username":"x"}"#),
            ("ReadMe.pdf", "x"),
        ] {
            zip.start_file(name, options).unwrap();
            zip.write_all(content.as_bytes()).unwrap();
        }
        let file = write(&dir, "export.zip", &zip.finish().unwrap().into_inner());
        let outcome = repo.import_history(&[file]).unwrap();
        assert_eq!(
            (outcome.added, outcome.skipped),
            (1, vec!["user.json".to_string()])
        );
        assert!(repo.listens(None, None).unwrap()[0].counted);

        let other = write(&dir, "notes.json", b"{\"a\":1}");
        assert!(repo.import_history(&[other]).is_err());
    }

    struct Fake(Vec<Track>);

    #[async_trait]
    impl Songs for Fake {
        async fn songs(&self, _: &str) -> Result<Vec<Track>> {
            Ok(self.0.clone())
        }
        async fn by_id(&self, _: &str) -> Result<Track> {
            unreachable!()
        }
    }

    #[tokio::test]
    async fn finds_the_video_of_a_song_once() {
        let (dir, repo) = repo();
        let file = write(&dir, "a.json", EXTENDED.as_bytes());
        repo.import_history(&[file]).unwrap();
        let id = repo.listens(None, None).unwrap()[0].track.video_id.clone();
        assert!(id.starts_with("heard:"));
        let song = |id: &str, title: &str, artist: &str| Track {
            title: title.into(),
            ..track(id, artist)
        };
        let nothing = Fake(vec![song("no", "Sun", "Bo")]);
        assert!(video_for(&repo, &nothing, &id).await.is_err());
        let found = Fake(vec![song("no", "Sun", "Bo"), song("yes", "Rain", "Ana")]);
        assert_eq!(video_for(&repo, &found, &id).await.unwrap(), "yes");
        // Not asked again.
        assert_eq!(video_for(&repo, &nothing, &id).await.unwrap(), "yes");
    }
}
