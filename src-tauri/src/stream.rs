//! Resolves a video id to a playable audio URL.

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use async_trait::async_trait;
use innertube_rs::{FormatFilter, Innertube, InnertubeError};
use serde::Serialize;
use tokio::sync::OnceCell;

use crate::error::{AppError, Code, Result};

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StreamInfo {
    pub url: String,
    pub mime_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bitrate: Option<u64>,
    /// Set only when 256 kbps was asked for: whether this is it, or why not.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max: Option<MaxState>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum MaxState {
    Max,
    Refused,
    Unavailable,
    Failed,
}

#[async_trait]
pub trait StreamResolver: Send + Sync {
    async fn resolve(&self, video_id: &str) -> Result<StreamInfo>;
    /// An M4A/AAC stream, for speakers that cannot decode WebM/Opus.
    async fn resolve_aac(&self, video_id: &str) -> Result<StreamInfo> {
        self.resolve(video_id).await
    }
}

/// The YouTube calls a resolution needs; faked in tests.
#[async_trait]
pub trait Youtube: Send + Sync {
    type Session: Send + Sync;
    async fn connect(&self) -> Result<Self::Session>;
    /// `None` when YouTube holds the URL back from this session; another may get it.
    async fn stream(&self, session: &Self::Session, video_id: &str) -> Result<Option<StreamInfo>>;
    /// The best M4A/AAC stream.
    async fn stream_aac(
        &self,
        session: &Self::Session,
        video_id: &str,
    ) -> Result<Option<StreamInfo>> {
        self.stream(session, video_id).await
    }
    /// False when the media server refuses the URL.
    async fn accepts(&self, url: &str) -> Result<bool>;
}

#[derive(Default)]
pub struct Live {
    http: reqwest::Client,
}

/// Sessions tried before giving up: roughly one new session in three is refused, and some
/// are given no URL.
const SESSIONS: u32 = 5;

pub struct InnertubeResolver<Y: Youtube = Live> {
    youtube: Y,
    session: tokio::sync::Mutex<Option<Arc<Y::Session>>>,
}

// Not derived: that would ask the session type for a Default too.
impl<Y: Youtube + Default> Default for InnertubeResolver<Y> {
    fn default() -> Self {
        Self {
            youtube: Y::default(),
            session: Default::default(),
        }
    }
}

pub(crate) fn map_error(error: InnertubeError) -> AppError {
    let code = match error {
        InnertubeError::Network(_) => Code::Network,
        _ => Code::Stream,
    };
    AppError::new(code, error.to_string())
}

/// The fault is the session's and not the video's: the formats came without a URL, or
/// YouTube took Kumo for a bot.
fn is_held_back(error: &InnertubeError) -> bool {
    match error {
        InnertubeError::Format(_) => true,
        InnertubeError::Restricted(reason) => reason.contains("not a bot"),
        _ => false,
    }
}

async fn live_stream(
    client: &Innertube,
    video_id: &str,
    filter: &FormatFilter,
) -> Result<Option<StreamInfo>> {
    let format = match client.get_streaming_data(video_id, filter).await {
        Ok(format) => format,
        Err(e) if is_held_back(&e) => return Ok(None),
        Err(e) => return Err(map_error(e)),
    };
    Ok(format.url.map(|url| StreamInfo {
        url,
        mime_type: format.mime_type,
        bitrate: Some(format.bitrate),
        max: None,
    }))
}

#[async_trait]
impl Youtube for Live {
    type Session = Innertube;

    async fn connect(&self) -> Result<Innertube> {
        Innertube::new().await.map_err(map_error)
    }

    async fn stream(&self, client: &Innertube, video_id: &str) -> Result<Option<StreamInfo>> {
        live_stream(client, video_id, &FormatFilter::default()).await
    }

    async fn stream_aac(&self, client: &Innertube, video_id: &str) -> Result<Option<StreamInfo>> {
        let filter = FormatFilter {
            container: Some("mp4".into()),
            ..Default::default()
        };
        live_stream(client, video_id, &filter).await
    }

    /// Asks exactly what the audio element asks first; the body is not read.
    async fn accepts(&self, url: &str) -> Result<bool> {
        let response = self
            .http
            .get(url)
            .header("Range", "bytes=0-")
            .timeout(Duration::from_secs(10))
            .send()
            .await
            .map_err(|e| AppError::new(Code::Network, e.without_url().to_string()))?;
        Ok(response.status() != reqwest::StatusCode::FORBIDDEN)
    }
}

impl<Y: Youtube> InnertubeResolver<Y> {
    async fn session(&self) -> Result<Arc<Y::Session>> {
        let mut slot = self.session.lock().await;
        if let Some(session) = &*slot {
            return Ok(session.clone());
        }
        let session = Arc::new(self.youtube.connect().await?);
        *slot = Some(session.clone());
        Ok(session)
    }
}

impl<Y: Youtube> InnertubeResolver<Y> {
    async fn resolve_as(&self, video_id: &str, aac: bool) -> Result<StreamInfo> {
        // YouTube answers 403 to every URL of some sessions and gives others no URL at all,
        // so such a session is dropped.
        for attempt in 1..=SESSIONS {
            let session = self.session().await?;
            let stream = if aac {
                self.youtube.stream_aac(&session, video_id).await?
            } else {
                self.youtube.stream(&session, video_id).await?
            };
            let why = match stream {
                Some(stream) if self.youtube.accepts(&stream.url).await? => return Ok(stream),
                Some(_) => "stream URL refused (HTTP 403)",
                None => "no stream URL given",
            };
            tracing::warn!(video_id, attempt, "{why}, new session");
            let mut slot = self.session.lock().await;
            if slot.as_ref().is_some_and(|s| Arc::ptr_eq(s, &session)) {
                *slot = None;
            }
        }
        Err(AppError::new(
            Code::Stream,
            "YouTube gave no stream URL that works",
        ))
    }
}

#[async_trait]
impl<Y: Youtube> StreamResolver for InnertubeResolver<Y> {
    async fn resolve(&self, video_id: &str) -> Result<StreamInfo> {
        self.resolve_as(video_id, false).await
    }

    async fn resolve_aac(&self, video_id: &str) -> Result<StreamInfo> {
        self.resolve_as(video_id, true).await
    }
}

/// Tries `B` when `A` fails; if both do, `A`'s error is the one reported.
pub struct Fallback<A, B>(pub A, pub B);

#[async_trait]
impl<A: StreamResolver, B: StreamResolver> StreamResolver for Fallback<A, B> {
    async fn resolve(&self, video_id: &str) -> Result<StreamInfo> {
        match self.0.resolve(video_id).await {
            Ok(stream) => Ok(stream),
            Err(first) => self.1.resolve(video_id).await.map_err(|second| {
                tracing::warn!(video_id, "backup source failed too: {second:?}");
                first
            }),
        }
    }

    async fn resolve_aac(&self, video_id: &str) -> Result<StreamInfo> {
        match self.0.resolve_aac(video_id).await {
            Ok(stream) => Ok(stream),
            Err(first) => self.1.resolve_aac(video_id).await.map_err(|second| {
                tracing::warn!(video_id, "backup source failed too: {second:?}");
                first
            }),
        }
    }
}

/// The user's own `yt-dlp`, if there is one beside Kumo or on the PATH. It reads
/// YouTube its own way, so it often still works when the built-in reader does not.
pub struct YtDlp(Option<std::path::PathBuf>);

impl YtDlp {
    pub fn find() -> Self {
        let name = if cfg!(windows) {
            "yt-dlp.exe"
        } else {
            "yt-dlp"
        };
        let beside = std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(std::path::Path::to_path_buf));
        let path = std::env::var_os("PATH").unwrap_or_default();
        Self(
            beside
                .into_iter()
                .chain(std::env::split_paths(&path))
                .map(|dir| dir.join(name))
                .find(|file| file.is_file()),
        )
    }
}

/// `<extension> <url>`, as asked for with `--print`.
fn parse_printed(output: &str) -> Option<StreamInfo> {
    let (ext, url) = output.lines().next()?.trim().split_once(' ')?;
    url.starts_with("https://").then(|| StreamInfo {
        url: url.to_string(),
        mime_type: if ext == "webm" {
            "audio/webm".into()
        } else {
            "audio/mp4".into()
        },
        bitrate: None,
        max: None,
    })
}

#[async_trait]
impl StreamResolver for YtDlp {
    async fn resolve(&self, video_id: &str) -> Result<StreamInfo> {
        self.run(video_id, "bestaudio").await
    }

    async fn resolve_aac(&self, video_id: &str) -> Result<StreamInfo> {
        self.run(video_id, "bestaudio[ext=m4a]").await
    }
}

impl YtDlp {
    async fn run(&self, video_id: &str, format: &str) -> Result<StreamInfo> {
        let fail = |message: String| AppError::new(Code::Stream, message);
        let program = self.0.as_ref().ok_or_else(|| fail("No yt-dlp".into()))?;
        if !video_id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        {
            return Err(fail("Not a video id".into()));
        }
        let mut command = tokio::process::Command::new(program);
        command
            .args(["--no-playlist", "--no-warnings", "-f", format])
            .args(["--print", "%(ext)s %(url)s", "--"])
            .arg(format!("https://music.youtube.com/watch?v={video_id}"))
            .kill_on_drop(true);
        // No console window flashing up.
        #[cfg(windows)]
        command.creation_flags(0x0800_0000);
        let output = tokio::time::timeout(Duration::from_secs(40), command.output())
            .await
            .map_err(|_| fail("yt-dlp timed out".into()))?
            .map_err(|e| fail(e.to_string()))?;
        parse_printed(&String::from_utf8_lossy(&output.stdout))
            .ok_or_else(|| fail("yt-dlp found no audio".into()))
    }
}

struct Entry {
    cell: Arc<OnceCell<StreamInfo>>,
    used: Instant,
    created: Instant,
}

/// LRU of resolved URLs with a time limit. Concurrent calls for one video share
/// a single resolution, and a failed resolution is retried by the next call.
pub struct CachedResolver<R> {
    inner: R,
    ttl: Duration,
    capacity: usize,
    entries: Mutex<HashMap<String, Entry>>,
    /// The last URLs handed out, with their videos.
    recent: Mutex<VecDeque<(String, String)>>,
}

impl<R: StreamResolver> CachedResolver<R> {
    pub fn new(inner: R, ttl: Duration, capacity: usize) -> Self {
        Self {
            inner,
            ttl,
            capacity,
            entries: Mutex::new(HashMap::new()),
            recent: Default::default(),
        }
    }

    /// So that `video_of` also knows URLs resolved elsewhere (signed in).
    pub(crate) fn remember(&self, url: &str, video_id: &str) {
        let mut recent = self.recent.lock().unwrap_or_else(|e| e.into_inner());
        recent.retain(|(known, _)| known != url);
        recent.push_back((url.to_string(), video_id.to_string()));
        // Kept past the cache: a song can outlast its cache entry.
        if recent.len() > self.capacity {
            recent.pop_front();
        }
    }

    fn cell(&self, video_id: &str, fresh: bool) -> Arc<OnceCell<StreamInfo>> {
        let now = Instant::now();
        let mut entries = self.entries.lock().unwrap_or_else(|e| e.into_inner());
        // An unresolved cell is in flight, so it is shared whatever its age.
        entries.retain(|_, e| !e.cell.initialized() || now - e.created < self.ttl);
        if fresh && entries.get(video_id).is_some_and(|e| e.cell.initialized()) {
            entries.remove(video_id);
        }
        if !entries.contains_key(video_id) && entries.len() >= self.capacity {
            let oldest = entries
                .iter()
                .min_by_key(|(_, e)| e.used)
                .map(|(k, _)| k.clone());
            if let Some(key) = oldest {
                entries.remove(&key);
            }
        }
        let entry = entries
            .entry(video_id.to_string())
            .or_insert_with(|| Entry {
                cell: Arc::default(),
                used: now,
                created: now,
            });
        entry.used = now;
        entry.cell.clone()
    }

    /// Not cached: asked once per Track, only while casting.
    pub async fn resolve_aac(&self, video_id: &str) -> Result<StreamInfo> {
        self.inner.resolve_aac(video_id).await
    }

    /// The video a URL handed out by `resolve` belongs to.
    pub fn video_of(&self, url: &str) -> Option<String> {
        let recent = self.recent.lock().unwrap_or_else(|e| e.into_inner());
        recent
            .iter()
            .rev()
            .find(|(known, _)| known == url)
            .map(|(_, video)| video.clone())
    }

    /// `fresh` skips a cached URL, for retrying after playback failed.
    pub async fn resolve(&self, video_id: &str, fresh: bool) -> Result<StreamInfo> {
        let cell = self.cell(video_id, fresh);
        let stream = cell
            .get_or_try_init(|| self.inner.resolve(video_id))
            .await
            .cloned()?;
        self.remember(&stream.url, video_id);
        Ok(stream)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[derive(Default)]
    struct Fake {
        calls: AtomicUsize,
        fail: bool,
    }

    #[async_trait]
    impl StreamResolver for Fake {
        async fn resolve(&self, video_id: &str) -> Result<StreamInfo> {
            let call = self.calls.fetch_add(1, Ordering::SeqCst);
            tokio::time::sleep(Duration::from_millis(5)).await;
            if self.fail {
                return Err(AppError::new(Code::Stream, "nope"));
            }
            Ok(StreamInfo {
                url: format!("{video_id}#{call}"),
                mime_type: "audio/webm".into(),
                bitrate: None,
                max: None,
            })
        }
    }

    fn cached(ttl: u64, capacity: usize) -> CachedResolver<Fake> {
        CachedResolver::new(Fake::default(), Duration::from_millis(ttl), capacity)
    }

    #[tokio::test]
    async fn the_backup_is_used_only_when_the_first_source_fails() {
        let failing = || Fake {
            fail: true,
            ..Default::default()
        };
        let backed = Fallback(failing(), Fake::default());
        assert_eq!(backed.resolve("a").await.unwrap().url, "a#0");
        let unused = Fallback(Fake::default(), Fake::default());
        unused.resolve("a").await.unwrap();
        assert_eq!(unused.1.calls.load(Ordering::SeqCst), 0);
        assert!(Fallback(failing(), failing()).resolve("a").await.is_err());
        assert_eq!(
            parse_printed("webm https://x/y\n").unwrap().mime_type,
            "audio/webm"
        );
        assert_eq!(parse_printed("ERROR: nope"), None);
    }

    #[tokio::test]
    async fn caches_until_expiry() {
        let cache = cached(40, 4);
        assert_eq!(cache.resolve("a", false).await.unwrap().url, "a#0");
        assert_eq!(cache.resolve("a", false).await.unwrap().url, "a#0");
        tokio::time::sleep(Duration::from_millis(60)).await;
        assert_eq!(cache.resolve("a", false).await.unwrap().url, "a#1");
    }

    #[tokio::test]
    async fn concurrent_calls_share_one_resolution() {
        let cache = cached(1000, 4);
        let (a, b) = tokio::join!(cache.resolve("a", false), cache.resolve("a", false));
        assert_eq!(a.unwrap(), b.unwrap());
        assert_eq!(cache.inner.calls.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn evicts_the_least_recently_used() {
        let cache = cached(1000, 2);
        cache.resolve("a", false).await.unwrap();
        cache.resolve("b", false).await.unwrap();
        cache.resolve("a", false).await.unwrap();
        cache.resolve("c", false).await.unwrap();
        assert_eq!(cache.resolve("a", false).await.unwrap().url, "a#0");
        assert_eq!(cache.resolve("b", false).await.unwrap().url, "b#3");
    }

    #[tokio::test]
    async fn knows_which_video_a_url_was_for_after_it_left_the_cache() {
        let cache = cached(0, 2);
        cache.resolve("a", false).await.unwrap();
        cache.resolve("b", false).await.unwrap();
        assert_eq!(cache.video_of("a#0").as_deref(), Some("a"));
        cache.resolve("c", false).await.unwrap();
        assert_eq!(cache.video_of("a#0"), None);
        assert_eq!(cache.video_of("c#2").as_deref(), Some("c"));
    }

    #[tokio::test]
    async fn fresh_skips_the_cache() {
        let cache = cached(1000, 4);
        cache.resolve("a", false).await.unwrap();
        assert_eq!(cache.resolve("a", true).await.unwrap().url, "a#1");
    }

    /// Sessions are numbered; only those from `first_good` on give working URLs.
    #[derive(Default)]
    struct FakeYoutube {
        sessions: AtomicUsize,
        first_good: usize,
        /// The bad sessions give no URL, instead of one that is refused.
        holds_back: bool,
    }

    #[async_trait]
    impl Youtube for FakeYoutube {
        type Session = usize;
        async fn connect(&self) -> Result<usize> {
            Ok(self.sessions.fetch_add(1, Ordering::SeqCst))
        }
        async fn stream(&self, session: &usize, video_id: &str) -> Result<Option<StreamInfo>> {
            if video_id == "deleted" {
                return Err(AppError::new(Code::Stream, "Video unavailable"));
            }
            let given = !self.holds_back || *session >= self.first_good;
            Ok(given.then(|| StreamInfo {
                url: format!("{video_id}@{session}"),
                mime_type: "audio/webm".into(),
                bitrate: None,
                max: None,
            }))
        }
        async fn accepts(&self, url: &str) -> Result<bool> {
            let session: usize = url.split('@').nth(1).unwrap().parse().unwrap();
            Ok(session >= self.first_good)
        }
    }

    fn resolver(first_good: usize, holds_back: bool) -> InnertubeResolver<FakeYoutube> {
        InnertubeResolver {
            youtube: FakeYoutube {
                first_good,
                holds_back,
                ..Default::default()
            },
            session: Default::default(),
        }
    }

    #[tokio::test]
    async fn bad_sessions_are_replaced_and_a_good_one_is_kept() {
        for holds_back in [false, true] {
            let resolver = resolver(2, holds_back);
            assert_eq!(resolver.resolve("a").await.unwrap().url, "a@2");
            assert_eq!(resolver.resolve_aac("b").await.unwrap().url, "b@2");
            assert_eq!(resolver.youtube.sessions.load(Ordering::SeqCst), 3);
        }
    }

    #[tokio::test]
    async fn gives_up_when_every_session_is_bad() {
        for holds_back in [false, true] {
            let resolver = resolver(usize::MAX, holds_back);
            assert_eq!(resolver.resolve("a").await.unwrap_err().code, Code::Stream);
            assert_eq!(
                resolver.youtube.sessions.load(Ordering::SeqCst),
                SESSIONS as usize
            );
        }
    }

    #[tokio::test]
    async fn a_video_that_cannot_be_played_is_asked_for_once() {
        let resolver = resolver(0, false);
        let error = resolver.resolve("deleted").await.unwrap_err();
        assert_eq!(error.message, "Video unavailable");
        assert_eq!(resolver.youtube.sessions.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn tells_a_bad_session_from_a_video_that_cannot_be_played() {
        let restricted = |why: &str| InnertubeError::Restricted(why.into());
        assert!(is_held_back(&InnertubeError::Format("no URL".into())));
        assert!(is_held_back(&restricted(
            "LOGIN_REQUIRED (Sign in to confirm you’re not a bot)"
        )));
        for why in [
            "LOGIN_REQUIRED (Sign in to confirm your age)",
            "ERROR (Video unavailable)",
        ] {
            assert!(!is_held_back(&restricted(why)));
        }
    }

    #[tokio::test]
    async fn failures_are_not_cached() {
        let cache = CachedResolver::new(
            Fake {
                fail: true,
                ..Default::default()
            },
            Duration::from_secs(1),
            4,
        );
        assert_eq!(
            cache.resolve("a", false).await.unwrap_err().code,
            Code::Stream
        );
        cache.resolve("a", false).await.unwrap_err();
        assert_eq!(cache.inner.calls.load(Ordering::SeqCst), 2);
    }
}
