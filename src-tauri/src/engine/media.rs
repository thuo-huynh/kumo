//! The bytes of one stream, held in RAM and never written to disk. A thread of its own
//! fetches them in ranged chunks; readers block until the chunk they need is there.

use std::collections::HashMap;
use std::io::{self, Read, Seek, SeekFrom};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::Duration;

use symphonia::core::io::MediaSource;

use crate::error::{AppError, Code};

/// One ranged answer.
pub struct Part {
    pub bytes: Vec<u8>,
    /// Length of the whole resource.
    pub total: u64,
}

#[derive(Debug, Clone)]
pub enum FetchError {
    /// The URL no longer works (HTTP 403 or 410): ask for another one.
    Expired,
    /// Worth trying again.
    Network(String),
    /// Trying again would not help.
    Failed(String),
}

/// What the engine needs from the network; faked in tests.
pub trait Network: Send + Sync {
    /// Bytes `start..start + len`, or fewer at the end of the resource.
    fn fetch(&self, url: &str, start: u64, len: u64) -> Result<Part, FetchError>;
    /// A new URL for the same audio as `url`.
    fn refresh(&self, url: &str) -> Result<String, AppError>;
}

#[derive(Debug, Clone, Copy)]
pub struct Limits {
    /// Bytes asked for at once.
    pub chunk: u64,
    /// Chunks kept in RAM. Half of them are read ahead.
    pub keep: u64,
    /// Waits between tries while the network fails.
    pub retries: &'static [Duration],
}

const RETRIES: &[Duration] = &[
    Duration::from_millis(500),
    Duration::from_secs(1),
    Duration::from_secs(2),
    Duration::from_secs(4),
    Duration::from_secs(8),
];

impl Default for Limits {
    fn default() -> Self {
        Self {
            chunk: 256 * 1024,
            // 64 MiB: a whole song many times over, and an hour-long mix never more.
            keep: 256,
            retries: RETRIES,
        }
    }
}

/// URLs asked for again in a row before giving up.
const REFRESHES: u32 = 3;

#[derive(Default)]
struct State {
    len: Option<u64>,
    chunks: HashMap<u64, Arc<Vec<u8>>>,
    /// The chunk a reader last asked for; fetching continues from there.
    want: u64,
    error: Option<AppError>,
    /// A URL for what turned out to be other bytes than these.
    replaced_by: Option<String>,
    closed: bool,
}

struct Shared {
    state: Mutex<State>,
    changed: Condvar,
    limits: Limits,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn wait<'a>(&self, guard: MutexGuard<'a, State>) -> MutexGuard<'a, State> {
        self.changed.wait(guard).unwrap_or_else(|e| e.into_inner())
    }

    /// Between tries. `close` ends it early; a reader's notify only shortens it.
    fn pause<'a>(&self, guard: MutexGuard<'a, State>, delay: Duration) -> MutexGuard<'a, State> {
        self.changed
            .wait_timeout(guard, delay)
            .unwrap_or_else(|e| e.into_inner())
            .0
    }

    /// The next chunk to fetch, if any is wanted now.
    fn missing(&self, state: &State) -> Option<u64> {
        let Some(len) = state.len else {
            return Some(0);
        };
        let count = len.div_ceil(self.limits.chunk);
        let end = count.min(state.want + (self.limits.keep / 2).max(1));
        (state.want..end).find(|index| !state.chunks.contains_key(index))
    }

    fn insert(&self, state: &mut State, index: u64, bytes: Vec<u8>) {
        state.chunks.insert(index, Arc::new(bytes));
        while state.chunks.len() as u64 > self.limits.keep {
            let want = state.want;
            // Chunk 0 holds the headers every new reader starts from.
            let farthest = state
                .chunks
                .keys()
                .copied()
                .filter(|&i| i != 0 && i != want)
                .max_by_key(|&i| i.abs_diff(want));
            let Some(farthest) = farthest else { break };
            state.chunks.remove(&farthest);
        }
    }

    fn download(&self, network: &dyn Network, mut url: String) {
        let (mut failures, mut refreshes) = (0usize, 0u32);
        loop {
            let index = {
                let mut state = self.lock();
                loop {
                    if state.closed {
                        return;
                    }
                    if state.error.is_some() {
                        // A retry starts counting afresh.
                        (failures, refreshes) = (0, 0);
                    } else if let Some(index) = self.missing(&state) {
                        break index;
                    }
                    state = self.wait(state);
                }
            };
            let start = index * self.limits.chunk;
            let result = network.fetch(&url, start, self.limits.chunk);
            let mut state = self.lock();
            let error = match result {
                Ok(part) => {
                    let expected = self.limits.chunk.min(part.total.saturating_sub(start));
                    if state.len.is_some_and(|len| len != part.total) {
                        // The new URL is another encoding: these bytes do not join on.
                        state.replaced_by = Some(url.clone());
                        Some(AppError::new(Code::Stream, "The audio changed midway"))
                    } else if part.bytes.len() as u64 != expected {
                        // A short answer: a dropped connection. Ask again.
                        failures += 1;
                        (failures > self.limits.retries.len())
                            .then(|| AppError::new(Code::Network, "The download kept stopping"))
                    } else {
                        (failures, refreshes) = (0, 0);
                        state.len = Some(part.total);
                        self.insert(&mut state, index, part.bytes);
                        None
                    }
                }
                Err(FetchError::Expired) if refreshes < REFRESHES => {
                    drop(state);
                    let fresh = network.refresh(&url);
                    state = self.lock();
                    match fresh {
                        Ok(fresh) => {
                            refreshes += 1;
                            url = fresh;
                            None
                        }
                        Err(e) if e.code == Code::Network => {
                            failures += 1;
                            match self.limits.retries.get(failures - 1) {
                                Some(&delay) => {
                                    state = self.pause(state, delay);
                                    None
                                }
                                None => Some(e),
                            }
                        }
                        Err(e) => Some(e),
                    }
                }
                Err(FetchError::Expired) => Some(AppError::new(
                    Code::Stream,
                    "YouTube refused the stream URL",
                )),
                Err(FetchError::Network(message)) => {
                    failures += 1;
                    match self.limits.retries.get(failures - 1) {
                        Some(&delay) => {
                            tracing::warn!("audio fetch failed, retrying: {message}");
                            state = self.pause(state, delay);
                            None
                        }
                        None => Some(AppError::new(Code::Network, message)),
                    }
                }
                Err(FetchError::Failed(message)) => Some(AppError::new(Code::Stream, message)),
            };
            match error {
                // A fault reading ahead is nobody's problem until a reader gets there.
                Some(error) if error.code == Code::Network && state.want != index => {
                    failures = self.limits.retries.len().saturating_sub(1);
                }
                Some(error) => state.error = Some(error),
                None => {}
            }
            drop(state);
            self.changed.notify_all();
        }
    }
}

pub struct Media(Arc<Shared>);

impl Media {
    pub fn open(network: Arc<dyn Network>, url: String, limits: Limits) -> Self {
        let shared = Arc::new(Shared {
            state: Mutex::default(),
            changed: Condvar::new(),
            limits,
        });
        let downloading = shared.clone();
        std::thread::spawn(move || downloading.download(network.as_ref(), url));
        Self(shared)
    }

    /// Why reading stopped, if the download gave up.
    pub fn error(&self) -> Option<AppError> {
        self.0.lock().error.clone()
    }

    /// The URL to start over with, when the audio behind the old one changed.
    pub fn replaced_by(&self) -> Option<String> {
        self.0.lock().replaced_by.clone()
    }

    /// Lets the download try again after it gave up.
    pub fn retry(&self) {
        self.0.lock().error = None;
        self.0.changed.notify_all();
    }

    /// The first `len` bytes of chunk 0, waiting for it: the container's headers.
    pub fn head(&self, cancel: &Cancel) -> io::Result<Vec<u8>> {
        let mut reader = self.reader(cancel.clone());
        let mut head = vec![0; self.0.limits.chunk as usize];
        let mut filled = 0;
        while filled < head.len() {
            match reader.read(&mut head[filled..])? {
                0 => break,
                n => filled += n,
            }
        }
        head.truncate(filled);
        Ok(head)
    }

    pub fn reader(&self, cancel: Cancel) -> Reader {
        cancel.register(&self.0);
        Reader {
            shared: self.0.clone(),
            cancel,
            position: 0,
            skip: (0, 0),
        }
    }
}

impl Drop for Media {
    fn drop(&mut self) {
        self.0.lock().closed = true;
        self.0.changed.notify_all();
    }
}

/// Stops the readers of one decode, so a blocked read returns at once.
#[derive(Clone, Default)]
pub struct Cancel(Arc<CancelInner>);

#[derive(Default)]
struct CancelInner {
    cancelled: AtomicBool,
    /// Readers wait for what is fetched and never steer the download.
    quiet: bool,
    media: Mutex<Vec<std::sync::Weak<Shared>>>,
}

impl Cancel {
    /// For readers that must not disturb the one playing.
    pub fn quiet() -> Self {
        Self(Arc::new(CancelInner {
            quiet: true,
            ..CancelInner::default()
        }))
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.cancelled.load(Ordering::SeqCst)
    }

    fn register(&self, shared: &Arc<Shared>) {
        let mut media = self.0.media.lock().unwrap_or_else(|e| e.into_inner());
        media.push(Arc::downgrade(shared));
    }

    pub fn cancel(&self) {
        self.0.cancelled.store(true, Ordering::SeqCst);
        let media = self.0.media.lock().unwrap_or_else(|e| e.into_inner());
        for shared in media.iter().filter_map(std::sync::Weak::upgrade) {
            // Taking the lock makes sure a reader is either waiting or yet to check.
            drop(shared.lock());
            shared.changed.notify_all();
        }
    }
}

pub struct Reader {
    shared: Arc<Shared>,
    cancel: Cancel,
    /// Position in the view, which leaves out `skip`.
    position: u64,
    /// `(from, len)`: bytes this view jumps over.
    skip: (u64, u64),
}

impl Reader {
    /// Makes this reader see the resource with `from..to` cut out.
    pub fn skipping(mut self, from: u64, to: u64) -> Self {
        self.skip = (from, to.saturating_sub(from));
        self
    }

    fn real(&self, position: u64) -> u64 {
        if position >= self.skip.0 {
            position + self.skip.1
        } else {
            position
        }
    }

    fn len(&self) -> Option<u64> {
        let len = self.shared.lock().len?;
        Some(len.saturating_sub(self.skip.1))
    }
}

impl Read for Reader {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let chunk = self.shared.limits.chunk;
        let real = self.real(self.position);
        let mut state = self.shared.lock();
        let bytes = loop {
            // Not `Interrupted`, which `read_exact` would retry for ever.
            if self.cancel.is_cancelled() {
                return Err(io::Error::other("cancelled"));
            }
            if state.len.is_some_and(|len| real >= len) {
                return Ok(0);
            }
            let index = real / chunk;
            let quiet = self.cancel.0.quiet;
            if quiet && state.closed {
                return Err(io::Error::other("closed"));
            }
            if !quiet && state.want != index {
                state.want = index;
                self.shared.changed.notify_all();
            }
            if let Some(bytes) = state.chunks.get(&index) {
                break bytes.clone();
            }
            if let Some(error) = &state.error {
                return Err(io::Error::other(error.message.clone()));
            }
            state = self.shared.wait(state);
        };
        drop(state);
        let offset = (real % chunk) as usize;
        let mut n = buf.len().min(bytes.len().saturating_sub(offset));
        // Stop at the cut, so the next read jumps it.
        if self.position < self.skip.0 {
            n = n.min((self.skip.0 - self.position) as usize);
        }
        buf[..n].copy_from_slice(&bytes[offset..offset + n]);
        self.position += n as u64;
        Ok(n)
    }
}

impl Seek for Reader {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        let target = match to {
            SeekFrom::Start(n) => Some(n),
            SeekFrom::Current(n) => self.position.checked_add_signed(n),
            SeekFrom::End(n) => self.len().and_then(|len| len.checked_add_signed(n)),
        };
        self.position = target.ok_or_else(|| io::Error::other("seek out of range"))?;
        Ok(self.position)
    }
}

impl MediaSource for Reader {
    fn is_seekable(&self) -> bool {
        true
    }

    fn byte_len(&self) -> Option<u64> {
        self.len()
    }
}
