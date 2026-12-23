//! Tracks kept on this computer: what is wanted, what is there, and fetching the rest.
//! The files are the very bytes YouTube serves to anyone; never a Premium stream (ADR-0023).

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use async_trait::async_trait;
use rusqlite::{params, OptionalExtension, Row};
use serde::Serialize;
use tokio::io::{AsyncSeekExt, AsyncWriteExt};

use crate::engine::media::{FetchError, Part};
use crate::error::{AppError, Code, Result};
use crate::files::{safe_name, OnDisk};
use crate::library::{now, LibraryRepo};
use crate::model::Track;
use crate::stream::StreamInfo;

pub const SCHEMA: &str = "
    CREATE TABLE downloads (
        video_id TEXT PRIMARY KEY, track_json TEXT NOT NULL,
        state TEXT NOT NULL DEFAULT 'waiting', source_id TEXT,
        file TEXT, mime TEXT, bytes INTEGER NOT NULL DEFAULT 0, total INTEGER,
        error TEXT, added_at INTEGER NOT NULL);
    CREATE TABLE download_keeps (
        owner TEXT NOT NULL, video_id TEXT NOT NULL, PRIMARY KEY (owner, video_id));
    CREATE TABLE kept_lists (owner TEXT PRIMARY KEY, name TEXT NOT NULL);
    CREATE TABLE song_cache (
        source_id TEXT PRIMARY KEY, file TEXT NOT NULL, mime TEXT NOT NULL,
        bytes INTEGER NOT NULL, used_at INTEGER NOT NULL);";

/// Who keeps a Track the user downloaded by itself.
pub const ALONE: &str = "track";
/// Bytes asked for at once.
const CHUNK: u64 = 1024 * 1024;
/// New addresses asked for before a download fails.
const REFRESHES: u32 = 3;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Download {
    pub track: Track,
    /// `waiting`, `done` or `failed`.
    pub state: String,
    pub bytes: u64,
    pub total: Option<u64>,
    pub error: Option<String>,
    /// Kept by a playlist or album, not only by itself.
    pub by_list: bool,
}

/// A playlist or album whose Tracks are kept.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct KeptList {
    pub owner: String,
    pub name: String,
}

/// What to fetch next.
#[derive(Debug, Clone)]
pub struct Job {
    pub track: Track,
    source: Option<String>,
    file: Option<PathBuf>,
    mime: Option<String>,
    total: Option<u64>,
}

fn download_from(row: &Row) -> rusqlite::Result<Option<Download>> {
    let track: String = row.get(0)?;
    Ok(serde_json::from_str(&track).ok().map(|track| Download {
        track,
        state: row.get(1).unwrap_or_default(),
        bytes: row.get(2).unwrap_or_default(),
        total: row.get(3).unwrap_or_default(),
        error: row.get(4).unwrap_or_default(),
        by_list: row.get(5).unwrap_or_default(),
    }))
}

fn json(track: &Track) -> Result<String> {
    serde_json::to_string(track).map_err(|e| AppError::new(Code::Internal, e.to_string()))
}

impl LibraryRepo {
    /// Wants `tracks` kept for `owner`, and nothing else for it when `only`.
    pub fn keep_tracks(&self, owner: &str, tracks: &[Track], only: bool) -> Result<()> {
        let mut db = self.db();
        let tx = db.transaction()?;
        if only {
            tx.execute("DELETE FROM download_keeps WHERE owner = ?1", [owner])?;
        }
        for track in tracks {
            tx.execute(
                "INSERT OR IGNORE INTO downloads (video_id, track_json, added_at) VALUES (?1, ?2, ?3)",
                params![track.video_id, json(track)?, now()],
            )?;
            tx.execute(
                "INSERT OR IGNORE INTO download_keeps VALUES (?1, ?2)",
                params![owner, track.video_id],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    /// The user no longer wants these kept by themselves. A list may still keep them.
    pub fn release_tracks(&self, ids: &[String]) -> Result<()> {
        let db = self.db();
        for id in ids {
            db.execute(
                "DELETE FROM download_keeps WHERE owner = ?1 AND video_id = ?2",
                params![ALONE, id],
            )?;
        }
        Ok(())
    }

    pub fn kept_lists(&self) -> Result<Vec<KeptList>> {
        let db = self.db();
        let mut statement = db.prepare("SELECT owner, name FROM kept_lists ORDER BY name")?;
        let rows = statement
            .query_map([], |r| {
                Ok(KeptList {
                    owner: r.get(0)?,
                    name: r.get(1)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        Ok(rows)
    }

    pub fn keep_list(&self, owner: &str, name: &str) -> Result<()> {
        self.db().execute(
            "INSERT OR REPLACE INTO kept_lists VALUES (?1, ?2)",
            params![owner, name],
        )?;
        Ok(())
    }

    pub fn release_list(&self, owner: &str) -> Result<()> {
        let db = self.db();
        db.execute("DELETE FROM kept_lists WHERE owner = ?1", [owner])?;
        db.execute("DELETE FROM download_keeps WHERE owner = ?1", [owner])?;
        Ok(())
    }

    /// Nothing at all is wanted any more.
    pub fn release_all(&self) -> Result<()> {
        self.db()
            .execute_batch("DELETE FROM kept_lists; DELETE FROM download_keeps;")?;
        Ok(())
    }

    /// Brings what kept Library playlists want in line with what they hold now. Albums and
    /// Catalog playlists keep what they held when chosen.
    pub fn sync_kept(&self) -> Result<()> {
        for KeptList { owner, .. } in self.kept_lists()? {
            let Some(id) = owner.strip_prefix("playlist:") else {
                continue;
            };
            match self.playlist(id) {
                Ok(page) => self.keep_tracks(&owner, &page.tracks, true)?,
                // The playlist was deleted.
                Err(e) if e.code == Code::NotFound => self.release_list(&owner)?,
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }

    /// Forgets the downloads nothing keeps, and hands back their files to delete.
    pub fn drop_unkept(&self) -> Result<Vec<PathBuf>> {
        let db = self.db();
        let unkept = "video_id NOT IN (SELECT video_id FROM download_keeps)";
        let files = db
            .prepare(&format!(
                "SELECT file FROM downloads WHERE file IS NOT NULL AND {unkept}"
            ))?
            .query_map([], |r| r.get::<_, String>(0).map(PathBuf::from))?
            .collect::<rusqlite::Result<_>>()?;
        db.execute(&format!("DELETE FROM downloads WHERE {unkept}"), [])?;
        Ok(files)
    }

    pub fn downloads(&self) -> Result<Vec<Download>> {
        let db = self.db();
        let mut statement = db.prepare(
            "SELECT track_json, state, bytes, total, error,
                    EXISTS (SELECT 1 FROM download_keeps k
                            WHERE k.video_id = d.video_id AND k.owner != 'track')
             FROM downloads d ORDER BY added_at DESC, rowid DESC",
        )?;
        let rows = statement
            .query_map([], download_from)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows.into_iter().flatten().collect())
    }

    /// The oldest one still to fetch, other than `passed`.
    pub fn next_download(&self, passed: &HashSet<String>) -> Result<Option<Job>> {
        let db = self.db();
        let mut statement = db.prepare(
            "SELECT track_json, source_id, file, mime, total FROM downloads
             WHERE state = 'waiting' ORDER BY added_at, rowid",
        )?;
        let jobs = statement.query_map([], |r| {
            let track: String = r.get(0)?;
            Ok(serde_json::from_str(&track).ok().map(|track| Job {
                track,
                source: r.get(1).unwrap_or_default(),
                file: r
                    .get::<_, Option<String>>(2)
                    .unwrap_or_default()
                    .map(PathBuf::from),
                mime: r.get(3).unwrap_or_default(),
                total: r.get(4).unwrap_or_default(),
            }))
        })?;
        for job in jobs {
            if let Some(job) = job? {
                if !passed.contains(&job.track.video_id) {
                    return Ok(Some(job));
                }
            }
        }
        Ok(None)
    }

    /// What is being written, so that it can go on after a restart. False when it is not
    /// wanted any more.
    fn begin_download(&self, id: &str, plan: &Plan) -> Result<bool> {
        Ok(self.db().execute(
            "UPDATE downloads SET source_id = ?2, file = ?3, mime = ?4, total = ?5, error = NULL
             WHERE video_id = ?1",
            params![
                id,
                plan.source,
                plan.path.to_string_lossy(),
                plan.mime,
                plan.total
            ],
        )? > 0)
    }

    pub fn download_progress(&self, id: &str, bytes: u64) -> Result<bool> {
        Ok(self.db().execute(
            "UPDATE downloads SET bytes = ?2 WHERE video_id = ?1 AND state = 'waiting'",
            params![id, bytes],
        )? > 0)
    }

    pub fn download_finished(&self, id: &str, bytes: u64) -> Result<bool> {
        Ok(self.db().execute(
            "UPDATE downloads SET state = 'done', bytes = ?2, total = ?2, error = NULL
             WHERE video_id = ?1",
            params![id, bytes],
        )? > 0)
    }

    pub fn download_failed(&self, id: &str, message: &str) -> Result<()> {
        self.db().execute(
            "UPDATE downloads SET state = 'failed', error = ?2 WHERE video_id = ?1",
            params![id, message],
        )?;
        Ok(())
    }

    /// Failed ones wait to be fetched again: one, or all.
    pub fn retry_downloads(&self, id: Option<&str>) -> Result<()> {
        self.db().execute(
            "UPDATE downloads SET state = 'waiting', error = NULL
             WHERE state = 'failed' AND (?1 IS NULL OR video_id = ?1)",
            [id],
        )?;
        Ok(())
    }

    /// Fetched from the start again, as when other audio was chosen or the file is gone.
    pub fn redo_download(&self, id: &str) -> Result<Option<PathBuf>> {
        let db = self.db();
        let file: Option<Option<String>> = db
            .query_row(
                "SELECT file FROM downloads WHERE video_id = ?1",
                [id],
                |r| r.get(0),
            )
            .optional()?;
        db.execute(
            "UPDATE downloads SET state = 'waiting', source_id = NULL, file = NULL, mime = NULL,
                    bytes = 0, total = NULL, error = NULL WHERE video_id = ?1",
            [id],
        )?;
        Ok(file.flatten().map(PathBuf::from))
    }

    /// The Tracks that play without a network.
    pub fn playable_offline(&self) -> Result<Vec<String>> {
        let db = self.db();
        let mut statement = db.prepare(
            "SELECT video_id FROM downloads WHERE state = 'done'
             UNION SELECT source_id FROM song_cache
                WHERE source_id NOT IN (SELECT video_id FROM sources)
             UNION SELECT s.video_id FROM sources s JOIN song_cache c USING (source_id)",
        )?;
        let ids = statement
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(ids)
    }

    /// Bytes on the disk for downloads.
    pub fn downloaded_bytes(&self) -> Result<u64> {
        Ok(self
            .db()
            .query_row("SELECT COALESCE(SUM(bytes), 0) FROM downloads", [], |r| {
                r.get(0)
            })?)
    }

    /// The downloaded audio of `source` for the Track `id`.
    pub fn downloaded(&self, id: &str, source: &str) -> Result<Option<OnDisk>> {
        Ok(self
            .db()
            .query_row(
                "SELECT file, mime FROM downloads
                 WHERE video_id = ?1 AND source_id = ?2 AND state = 'done'",
                [id, source],
                |r| {
                    Ok(OnDisk {
                        path: PathBuf::from(r.get::<_, String>(0)?),
                        mime: r.get(1)?,
                    })
                },
            )
            .optional()?)
    }
}

/// The two things a download needs from the outside; faked in tests.
#[async_trait]
pub trait Origin: Send + Sync {
    /// Where the audio of `source` is. `fresh` when the last address stopped working.
    async fn stream(&self, source: &str, fresh: bool) -> Result<StreamInfo>;
    async fn part(&self, url: &str, start: u64, len: u64) -> std::result::Result<Part, FetchError>;
}

/// One file being written.
struct Plan {
    source: String,
    path: PathBuf,
    mime: String,
    total: u64,
}

pub(crate) fn extension(mime: &str) -> &'static str {
    match mime.split(';').next().unwrap_or_default().trim() {
        "audio/webm" => "webm",
        "audio/mpeg" | "audio/mp3" => "mp3",
        "audio/ogg" => "ogg",
        _ => "m4a",
    }
}

/// `file.webm` while it is being written.
pub fn partial(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".part");
    PathBuf::from(name)
}

pub fn plain(mime: &str) -> String {
    mime.split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .to_string()
}

pub enum Outcome {
    Done {
        path: PathBuf,
        bytes: u64,
    },
    /// Told to stop; what was fetched stays for later.
    Stopped,
}

/// Fetches the audio of `source` into a file beside `stem`, going on from an earlier part of
/// the same audio. `begin` and `progress` return false to stop.
pub async fn fetch(
    origin: &dyn Origin,
    source: &str,
    stem: &Path,
    earlier: Option<(&Path, &str, u64)>,
    mut begin: impl FnMut(&Path, &str, u64) -> Result<bool> + Send,
    mut progress: impl FnMut(u64) -> Result<bool> + Send,
) -> Result<Outcome> {
    let refused = || AppError::new(Code::Stream, "The audio address was refused");
    let mut stream = origin.stream(source, false).await?;
    // The first bytes tell the size, which tells whether an earlier part is of this audio.
    let mut refreshes = 0;
    let (first, mime) = loop {
        match origin.part(&stream.url, 0, CHUNK).await {
            Ok(part) => break (part, plain(&stream.mime_type)),
            Err(FetchError::Expired) if refreshes < REFRESHES => {
                refreshes += 1;
                stream = origin.stream(source, true).await?;
            }
            Err(FetchError::Expired) => return Err(refused()),
            Err(FetchError::Network(m)) => return Err(AppError::new(Code::Network, m)),
            Err(FetchError::Failed(m)) => return Err(AppError::new(Code::Stream, m)),
        }
    };
    let total = first.total;
    if total == 0 {
        return Err(AppError::new(Code::Stream, "The audio is empty"));
    }
    let same = earlier.filter(|(_, m, t)| *m == mime && *t == total);
    let path = match same {
        Some((path, ..)) => path.to_path_buf(),
        None => {
            let mut name = stem.as_os_str().to_owned();
            name.push(".");
            name.push(extension(&mime));
            PathBuf::from(name)
        }
    };
    let part_path = partial(&path);
    if let Some(dir) = path.parent() {
        tokio::fs::create_dir_all(dir).await?;
    }
    if !begin(&path, &mime, total)? {
        return Ok(Outcome::Stopped);
    }
    let mut have = match same {
        Some(_) => tokio::fs::metadata(&part_path)
            .await
            .map_or(0, |m| m.len())
            .min(total),
        None => 0,
    };
    let mut file = tokio::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(false)
        .open(&part_path)
        .await?;
    file.set_len(have).await?;
    file.seek(std::io::SeekFrom::Start(have)).await?;
    if have == 0 {
        file.write_all(&first.bytes).await?;
        have = first.bytes.len() as u64;
    }
    drop(first);
    let mut failures = 0;
    while have < total {
        if !progress(have)? {
            file.flush().await?;
            return Ok(Outcome::Stopped);
        }
        let error = match origin.part(&stream.url, have, CHUNK).await {
            Ok(part) if part.total == total && !part.bytes.is_empty() => {
                file.write_all(&part.bytes).await?;
                have += part.bytes.len() as u64;
                (failures, refreshes) = (0, 0);
                continue;
            }
            Ok(_) => return Err(AppError::new(Code::Stream, "The audio changed midway")),
            Err(FetchError::Expired) if refreshes < REFRESHES => {
                refreshes += 1;
                stream = origin.stream(source, true).await?;
                continue;
            }
            Err(FetchError::Expired) => refused(),
            Err(FetchError::Failed(m)) => AppError::new(Code::Stream, m),
            Err(FetchError::Network(m)) => {
                failures += 1;
                if failures < 4 {
                    tokio::time::sleep(std::time::Duration::from_secs(failures)).await;
                    continue;
                }
                AppError::new(Code::Network, m)
            }
        };
        file.flush().await?;
        return Err(error);
    }
    // On the disk before it takes the real name, so a crash cannot leave a hollow file.
    file.sync_all().await?;
    drop(file);
    tokio::fs::rename(&part_path, &path).await?;
    Ok(Outcome::Done { path, bytes: total })
}

/// Carries out one job, writing down how far it got. `tell` hears each step and says whether
/// to go on.
pub async fn run(
    library: &LibraryRepo,
    origin: &dyn Origin,
    dir: &Path,
    job: &Job,
    mut tell: impl FnMut(u64, Option<u64>) -> bool + Send,
) -> Result<Outcome> {
    let id = &job.track.video_id;
    let source = library.source_of(id)?;
    let artist = job
        .track
        .artists
        .first()
        .map(|a| format!("{a} - "))
        .unwrap_or_default();
    let title = safe_name(&format!("{artist}{}", job.track.title));
    let stem = dir.join(format!("{title} [{}]", safe_name(id)));
    let earlier = match (&job.file, &job.mime, job.total) {
        (Some(file), Some(mime), Some(total)) if job.source.as_deref() == Some(&source) => {
            Some((file.as_path(), mime.as_str(), total))
        }
        _ => None,
    };
    let total = std::sync::atomic::AtomicU64::new(0);
    let relaxed = std::sync::atomic::Ordering::Relaxed;
    let outcome = fetch(
        origin,
        &source,
        &stem,
        earlier,
        |path, mime, size| {
            total.store(size, relaxed);
            library.begin_download(
                id,
                &Plan {
                    source: source.clone(),
                    path: path.into(),
                    mime: mime.into(),
                    total: size,
                },
            )
        },
        |bytes| {
            let wanted = library.download_progress(id, bytes)?;
            Ok(tell(bytes, Some(total.load(relaxed))) && wanted)
        },
    )
    .await?;
    if let Outcome::Done { path, bytes } = &outcome {
        if !library.download_finished(id, *bytes)? {
            // Released while it was being fetched.
            let _ = std::fs::remove_file(path);
            return Ok(Outcome::Stopped);
        }
    }
    Ok(outcome)
}

/// Deletes a download's file, finished or not.
pub fn delete(path: &Path) {
    for file in [path.to_path_buf(), partial(path)] {
        match std::fs::remove_file(&file) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => tracing::warn!("a download was not deleted: {e}"),
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::history::tests::track;
    use std::sync::Mutex;

    /// Audio of `size` bytes for every id; `script` answers come first.
    pub(crate) struct Fake {
        pub size: usize,
        pub script: Mutex<Vec<FetchError>>,
        pub asked: Mutex<Vec<(String, u64)>>,
        pub fresh: Mutex<u32>,
    }

    impl Fake {
        pub(crate) fn new(size: usize) -> Self {
            Self {
                size,
                script: Default::default(),
                asked: Default::default(),
                fresh: Default::default(),
            }
        }

        fn bytes(&self) -> Vec<u8> {
            (0..self.size).map(|i| (i / 1000) as u8).collect()
        }
    }

    #[async_trait]
    impl Origin for Fake {
        async fn stream(&self, source: &str, fresh: bool) -> Result<StreamInfo> {
            *self.fresh.lock().unwrap() += u32::from(fresh);
            Ok(StreamInfo {
                url: format!("https://x/{source}"),
                mime_type: "audio/webm; codecs=\"opus\"".into(),
                bitrate: None,
                max: None,
            })
        }

        async fn part(
            &self,
            url: &str,
            start: u64,
            len: u64,
        ) -> std::result::Result<Part, FetchError> {
            self.asked.lock().unwrap().push((url.into(), start));
            if start > 0 {
                if let Some(error) = self.script.lock().unwrap().pop() {
                    return Err(error);
                }
            }
            let all = self.bytes();
            let end = (start + len).min(all.len() as u64);
            Ok(Part {
                bytes: all[start as usize..end as usize].to_vec(),
                total: all.len() as u64,
            })
        }
    }

    fn repo() -> (tempfile::TempDir, LibraryRepo) {
        let dir = tempfile::tempdir().unwrap();
        let repo = LibraryRepo::open(&dir.path().join("kumo.db")).unwrap();
        (dir, repo)
    }

    fn next(library: &LibraryRepo) -> Option<Job> {
        library.next_download(&HashSet::new()).unwrap()
    }

    const SIZE: usize = 2 * CHUNK as usize + 500;

    #[tokio::test]
    async fn fetches_in_parts_and_renames_at_the_end() {
        let (dir, library) = repo();
        let origin = Fake::new(SIZE);
        *origin.script.lock().unwrap() = vec![FetchError::Expired];
        library
            .keep_tracks(ALONE, &[track("a", "AC/DC")], false)
            .unwrap();
        let job = next(&library).unwrap();
        let mut steps = Vec::new();
        let done = run(&library, &origin, dir.path(), &job, |bytes, _| {
            steps.push(bytes);
            true
        })
        .await
        .unwrap();
        let Outcome::Done { path, .. } = done else {
            panic!("not done")
        };
        assert_eq!(std::fs::read(&path).unwrap(), origin.bytes());
        assert!(path.extension().is_some_and(|e| e == "webm") && !partial(&path).exists());
        assert!(path.to_string_lossy().contains("AC_DC"));
        // A refused address is asked for again once.
        assert_eq!(*origin.fresh.lock().unwrap(), 1);
        assert_eq!(steps[0], CHUNK);
        assert!(next(&library).is_none());
        let file = library.downloaded("a", "a").unwrap().unwrap();
        assert_eq!((file.path, file.mime.as_str()), (path, "audio/webm"));
        // Other audio was chosen since: this file is not it.
        assert!(library.downloaded("a", "b").unwrap().is_none());
    }

    #[tokio::test]
    async fn goes_on_where_it_stopped_after_a_restart() {
        let (dir, library) = repo();
        let origin = Fake::new(SIZE);
        library
            .keep_tracks(ALONE, &[track("a", "Ai")], false)
            .unwrap();
        let job = next(&library).unwrap();
        let mut left = 1;
        let stopped = run(&library, &origin, dir.path(), &job, |_, _| {
            left -= 1;
            left >= 0
        })
        .await
        .unwrap();
        assert!(matches!(stopped, Outcome::Stopped));
        let again = LibraryRepo::open(&dir.path().join("kumo.db")).unwrap();
        origin.asked.lock().unwrap().clear();
        let job = next(&again).unwrap();
        assert_eq!(again.downloads().unwrap()[0].bytes, 2 * CHUNK);
        run(&again, &origin, dir.path(), &job, |_, _| true)
            .await
            .unwrap();
        let starts: Vec<u64> = origin.asked.lock().unwrap().iter().map(|a| a.1).collect();
        assert_eq!(starts, [0, 2 * CHUNK]);
        let file = again.downloaded("a", "a").unwrap().unwrap();
        assert_eq!(std::fs::read(file.path).unwrap(), origin.bytes());
    }

    #[tokio::test]
    async fn a_failure_is_kept_and_can_be_retried() {
        let (dir, library) = repo();
        let origin = Fake::new(SIZE);
        *origin.script.lock().unwrap() = vec![FetchError::Failed("404".into())];
        library
            .keep_tracks(ALONE, &[track("a", "Ai")], false)
            .unwrap();
        let job = next(&library).unwrap();
        let error = run(&library, &origin, dir.path(), &job, |_, _| true)
            .await
            .err()
            .unwrap();
        assert_eq!(error.code, Code::Stream);
        library.download_failed("a", &error.message).unwrap();
        assert!(next(&library).is_none());
        library.retry_downloads(None).unwrap();
        assert!(next(&library).is_some());
    }

    #[tokio::test]
    async fn one_released_midway_leaves_nothing() {
        let (dir, library) = repo();
        let origin = Fake::new(SIZE);
        library
            .keep_tracks(ALONE, &[track("a", "Ai")], false)
            .unwrap();
        let job = next(&library).unwrap();
        let mut files = Vec::new();
        run(&library, &origin, dir.path(), &job, |_, _| {
            library.release_tracks(&["a".into()]).unwrap();
            files.extend(library.drop_unkept().unwrap());
            true
        })
        .await
        .unwrap();
        files.iter().for_each(|f| delete(f));
        assert!(library.downloads().unwrap().is_empty());
        let left = std::fs::read_dir(dir.path())
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().contains("[a]"))
            .count();
        assert_eq!(left, 0);
    }

    #[test]
    fn a_kept_playlist_follows_its_tracks() {
        let (_dir, library) = repo();
        let list = library.create_playlist("Mix").unwrap();
        let owner = format!("playlist:{}", list.id);
        for id in ["a", "b"] {
            library.add_track(&list.id, &track(id, "Ai")).unwrap();
        }
        library.keep_list(&owner, "Mix").unwrap();
        library
            .keep_tracks(ALONE, &[track("b", "Ai")], false)
            .unwrap();
        library.sync_kept().unwrap();
        let ids = || {
            let mut ids: Vec<_> = library
                .downloads()
                .unwrap()
                .into_iter()
                .map(|d| d.track.video_id)
                .collect();
            ids.sort();
            ids
        };
        assert_eq!(ids(), ["a", "b"]);
        // Out of the playlist: only what something else keeps stays.
        library.remove_track(&list.id, "a").unwrap();
        library.remove_track(&list.id, "b").unwrap();
        library.add_track(&list.id, &track("c", "Ai")).unwrap();
        library.sync_kept().unwrap();
        library.drop_unkept().unwrap();
        assert_eq!(ids(), ["b", "c"]);
        library.delete_playlist(&list.id).unwrap();
        library.sync_kept().unwrap();
        library.drop_unkept().unwrap();
        assert_eq!(ids(), ["b"]);
        assert!(library.kept_lists().unwrap().is_empty());
    }
}
