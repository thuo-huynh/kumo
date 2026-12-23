//! Songs kept for a while because they were played. The bytes are kept as they arrive, so
//! playing a song never fetches it twice; the least recently played go first (ADR-0023).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

use async_trait::async_trait;
use rusqlite::{params, OptionalExtension};
use sha1::{Digest, Sha1};

use crate::downloads::{delete, extension, partial, plain, Origin};
use crate::engine::media::{FetchError, Part};
use crate::error::Result;
use crate::files::{self, Audio, OnDisk};
use crate::library::{now, LibraryRepo};
use crate::stream::StreamInfo;

/// Fetched, and written, at once.
const BLOCK: u64 = 512 * 1024;
/// Songs being filled at the same time: the one playing, the next, and a few passed over.
const OPEN: usize = 8;

impl LibraryRepo {
    /// The whole song, if it is still there. Asking counts as playing it.
    pub fn cached_song(&self, source: &str) -> Result<Option<OnDisk>> {
        let db = self.db();
        let found = db
            .query_row(
                "SELECT file, mime FROM song_cache WHERE source_id = ?1",
                [source],
                |r| {
                    Ok(OnDisk {
                        path: PathBuf::from(r.get::<_, String>(0)?),
                        mime: r.get(1)?,
                    })
                },
            )
            .optional()?;
        let Some(found) = found else { return Ok(None) };
        if !found.path.is_file() {
            db.execute("DELETE FROM song_cache WHERE source_id = ?1", [source])?;
            return Ok(None);
        }
        db.execute(
            "UPDATE song_cache SET used_at = MAX(?2, (SELECT MAX(used_at) + 1 FROM song_cache))
             WHERE source_id = ?1",
            params![source, now()],
        )?;
        Ok(Some(found))
    }

    fn add_cached_song(&self, source: &str, file: &OnDisk, bytes: u64) -> Result<()> {
        self.db().execute(
            "INSERT OR REPLACE INTO song_cache VALUES (?1, ?2, ?3, ?4,
                MAX(?5, (SELECT COALESCE(MAX(used_at) + 1, 0) FROM song_cache)))",
            params![source, file.path.to_string_lossy(), file.mime, bytes, now()],
        )?;
        Ok(())
    }

    pub fn cached_bytes(&self) -> Result<u64> {
        Ok(self
            .db()
            .query_row("SELECT COALESCE(SUM(bytes), 0) FROM song_cache", [], |r| {
                r.get(0)
            })?)
    }

    /// Lets go of the least recently played until `limit` bytes are left; 0 empties it.
    pub fn trim_cache(&self, limit: u64) -> Result<()> {
        let mut total = self.cached_bytes()?;
        let db = self.db();
        while total > limit {
            let (source, file, bytes): (String, String, u64) = db.query_row(
                "SELECT source_id, file, bytes FROM song_cache ORDER BY used_at LIMIT 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )?;
            delete(Path::new(&file));
            db.execute("DELETE FROM song_cache WHERE source_id = ?1", [source])?;
            total = total.saturating_sub(bytes);
        }
        Ok(())
    }
}

/// A song that is played while it is fetched.
struct Filling {
    source: String,
    path: PathBuf,
    mime: String,
    url: Mutex<String>,
    /// One at a time: two readers of one block fetch it once.
    state: tokio::sync::Mutex<Filled>,
}

#[derive(Default)]
struct Filled {
    total: Option<u64>,
    blocks: BTreeSet<u64>,
    done: bool,
}

type Finished = Box<dyn Fn(&str, &OnDisk, u64) -> Result<()> + Send + Sync>;

pub struct SongCache {
    dir: PathBuf,
    open: Mutex<Vec<Arc<Filling>>>,
    origin: Arc<dyn Origin>,
    /// Hears of a song that is whole.
    finished: Arc<Finished>,
}

struct Reader {
    filling: Arc<Filling>,
    origin: Arc<dyn Origin>,
    finished: Arc<Finished>,
}

impl SongCache {
    pub fn new(
        dir: PathBuf,
        origin: Arc<dyn Origin>,
        finished: impl Fn(&str, &OnDisk, u64) -> Result<()> + Send + Sync + 'static,
    ) -> Self {
        // Parts are only of use to the run that wrote them.
        for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            if entry.path().extension().is_some_and(|e| e == "part") {
                let _ = std::fs::remove_file(entry.path());
            }
        }
        Self {
            dir,
            open: Default::default(),
            origin,
            finished: Arc::new(Box::new(finished)),
        }
    }

    fn open(&self) -> MutexGuard<'_, Vec<Arc<Filling>>> {
        self.open.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Starts keeping `source`, whose audio is at `stream`.
    pub fn begin(&self, source: &str, stream: &StreamInfo) {
        let mut open = self.open();
        let mime = plain(&stream.mime_type);
        if let Some(at) = open.iter().position(|f| f.source == source) {
            let known = open.remove(at);
            if known.mime == mime {
                *known.url.lock().unwrap_or_else(|e| e.into_inner()) = stream.url.clone();
                open.push(known);
                return;
            }
        }
        let name: String = Sha1::digest(source.as_bytes())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        if open.len() >= OPEN {
            let old = open.remove(0);
            // Whoever still reads it finds its file gone, and asks again.
            let _ = std::fs::remove_file(partial(&old.path));
        }
        let path = self.dir.join(format!("{name}.{}", extension(&mime)));
        let _ = std::fs::remove_file(partial(&path));
        open.push(Arc::new(Filling {
            source: source.into(),
            path,
            mime,
            url: Mutex::new(stream.url.clone()),
            state: Default::default(),
        }));
    }

    /// The song being filled for `source`.
    pub fn reader(&self, source: &str) -> Option<Arc<dyn Audio>> {
        let filling = self.open().iter().find(|f| f.source == source)?.clone();
        Some(Arc::new(Reader {
            filling,
            origin: self.origin.clone(),
            finished: self.finished.clone(),
        }))
    }

    /// Forgets the songs being filled.
    pub fn clear(&self) {
        for old in self.open().drain(..) {
            let _ = std::fs::remove_file(partial(&old.path));
        }
    }
}

impl Reader {
    async fn fetch(&self, start: u64) -> std::result::Result<Part, FetchError> {
        let url = || {
            self.filling
                .url
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clone()
        };
        match self.origin.part(&url(), start, BLOCK).await {
            Err(FetchError::Expired) => {}
            other => return other,
        }
        let fresh = self
            .origin
            .stream(&self.filling.source, true)
            .await
            .map_err(|e| FetchError::Network(e.message))?;
        if plain(&fresh.mime_type) != self.filling.mime {
            return Err(FetchError::Failed("The audio changed midway".into()));
        }
        *self.filling.url.lock().unwrap_or_else(|e| e.into_inner()) = fresh.url;
        self.origin.part(&url(), start, BLOCK).await
    }

    fn write(&self, at: u64, bytes: &[u8]) -> std::io::Result<()> {
        use std::io::{Seek, Write};
        let path = partial(&self.filling.path);
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(path)?;
        file.seek(std::io::SeekFrom::Start(at))?;
        file.write_all(bytes)
    }

    /// The block holding `at`, fetched and kept if it is new.
    async fn block(&self, at: u64) -> std::result::Result<Part, FetchError> {
        let index = at / BLOCK;
        let from = index * BLOCK;
        let mut state = self.filling.state.lock().await;
        if let (true, Some(total)) = (state.blocks.contains(&index), state.total) {
            let path = if state.done {
                self.filling.path.clone()
            } else {
                partial(&self.filling.path)
            };
            match files::read(&path, from, BLOCK) {
                Ok(part) if part.bytes.len() as u64 == BLOCK.min(total - from) => {
                    return Ok(Part {
                        bytes: part.bytes,
                        total,
                    })
                }
                // Cleared or trimmed meanwhile: played from the network again.
                _ => *state = Filled::default(),
            }
        }
        let part = self.fetch(from).await?;
        if state.total.is_some_and(|total| total != part.total) {
            return Err(FetchError::Failed("The audio changed midway".into()));
        }
        state.total = Some(part.total);
        // A full disk only means the song is not kept.
        match self.write(from, &part.bytes) {
            Ok(()) => {
                state.blocks.insert(index);
            }
            Err(e) => tracing::warn!("song cache: {e}"),
        }
        if !state.done && state.blocks.len() as u64 == part.total.div_ceil(BLOCK) {
            let file = OnDisk {
                path: self.filling.path.clone(),
                mime: self.filling.mime.clone(),
            };
            let kept = std::fs::rename(partial(&file.path), &file.path)
                .map_err(Into::into)
                .and_then(|()| (self.finished)(&self.filling.source, &file, part.total));
            match kept {
                Ok(()) => state.done = true,
                Err(e) => tracing::warn!("song cache: {e}"),
            }
        }
        Ok(part)
    }
}

#[async_trait]
impl Audio for Reader {
    fn mime(&self) -> String {
        self.filling.mime.clone()
    }

    async fn read(&self, start: u64, len: u64) -> std::result::Result<Part, FetchError> {
        let mut bytes = Vec::new();
        loop {
            let at = start + bytes.len() as u64;
            let block = self.block(at).await?;
            let skip = (at % BLOCK) as usize;
            let left = len as usize - bytes.len();
            let fresh = block.bytes.get(skip..).unwrap_or_default();
            bytes.extend_from_slice(&fresh[..left.min(fresh.len())]);
            let end = start + bytes.len() as u64;
            if bytes.len() as u64 >= len || end >= block.total || fresh.is_empty() {
                return Ok(Part {
                    bytes,
                    total: block.total,
                });
            }
        }
    }
}

/// Puts a whole song in the database and makes room for it.
pub fn keep(
    library: &LibraryRepo,
    limit: u64,
    source: &str,
    file: &OnDisk,
    bytes: u64,
) -> Result<()> {
    library.add_cached_song(source, file, bytes)?;
    library.trim_cache(limit)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::downloads::tests::Fake;

    const SIZE: usize = 2 * BLOCK as usize + 100;

    struct Rig {
        dir: tempfile::TempDir,
        library: Arc<LibraryRepo>,
        origin: Arc<Fake>,
        cache: SongCache,
    }

    fn rig(limit: u64) -> Rig {
        let dir = tempfile::tempdir().unwrap();
        let library = Arc::new(LibraryRepo::open(&dir.path().join("kumo.db")).unwrap());
        let origin = Arc::new(Fake::new(SIZE));
        let kept = library.clone();
        let cache = SongCache::new(
            dir.path().join("songs"),
            origin.clone(),
            move |source, file, bytes| keep(&kept, limit, source, file, bytes),
        );
        Rig {
            dir,
            library,
            origin,
            cache,
        }
    }

    impl Rig {
        async fn play(&self, source: &str) {
            let stream = self.origin.stream(source, false).await.unwrap();
            self.cache.begin(source, &stream);
            let reader = self.cache.reader(source).unwrap();
            let all = reader.read(0, SIZE as u64).await.unwrap();
            assert_eq!(all.bytes.len(), SIZE);
        }
    }

    #[tokio::test]
    async fn a_played_song_is_kept_without_fetching_it_twice() {
        let rig = rig(u64::MAX);
        let stream = rig.origin.stream("a", false).await.unwrap();
        rig.cache.begin("a", &stream);
        let reader = rig.cache.reader("a").unwrap();
        // The end first, as a WebM is read, then a stretch over two blocks.
        let tail = reader.read(SIZE as u64 - 10, 50).await.unwrap();
        assert_eq!((tail.bytes.len(), tail.total), (10, SIZE as u64));
        assert!(rig.library.cached_song("a").unwrap().is_none());
        let across = reader.read(BLOCK - 5, 10).await.unwrap();
        assert_eq!(across.bytes.len(), 10);
        assert_eq!(rig.origin.asked.lock().unwrap().len(), 3);
        let file = rig.library.cached_song("a").unwrap().unwrap();
        assert_eq!(std::fs::read(&file.path).unwrap().len(), SIZE);
        // Still served once whole.
        assert_eq!(reader.read(0, 4).await.unwrap().bytes.len(), 4);
        assert_eq!(rig.origin.asked.lock().unwrap().len(), 3);
        assert_eq!(rig.library.playable_offline().unwrap(), ["a"]);
    }

    #[tokio::test]
    async fn the_least_recently_played_goes_first_and_downloads_stay() {
        let rig = rig(2 * SIZE as u64);
        let own = rig.dir.path().join("own.webm");
        std::fs::write(&own, b"mine").unwrap();
        rig.play("a").await;
        rig.play("b").await;
        rig.library.cached_song("a").unwrap().unwrap();
        rig.play("c").await;
        assert!(rig.library.cached_song("b").unwrap().is_none());
        assert!(rig.library.cached_song("a").unwrap().is_some());
        assert_eq!(rig.library.cached_bytes().unwrap(), 2 * SIZE as u64);
        rig.library.trim_cache(0).unwrap();
        assert_eq!(rig.library.cached_bytes().unwrap(), 0);
        assert_eq!(std::fs::read_dir(&rig.cache.dir).unwrap().count(), 0);
        assert!(own.exists());
    }

    #[tokio::test]
    async fn a_song_cleared_while_it_plays_goes_on_from_the_network() {
        let rig = rig(u64::MAX);
        rig.play("a").await;
        let reader = rig.cache.reader("a").unwrap();
        rig.library.trim_cache(0).unwrap();
        assert_eq!(reader.read(0, 10).await.unwrap().bytes.len(), 10);
        rig.cache.clear();
        assert!(rig.cache.reader("a").is_none());
        assert_eq!(reader.read(BLOCK, 10).await.unwrap().bytes.len(), 10);
    }
}
