//! YouTube Premium's 256 kbps audio (docs/specs/youtube-signin.md). The sign-in is used
//! for two things, each only when the user turned it on: asking YouTube which formats a song
//! has, and writing a listen into the account's history. The cookies are sealed at rest and go
//! to YouTube only. Anything that fails plays the anonymous stream.
//!
//! The approach (a `WEB_REMIX` player request with the session, itags 774 and 141) follows
//! ShadeTube, BSD-4-Clause, see THIRD_PARTY_NOTICES.md.

pub mod commands;
mod live;
#[cfg(test)]
mod tests;

use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use async_trait::async_trait;
use innertube_rs::StreamingFormat;
use serde_json::Value;
use sha1::{Digest, Sha1};

use crate::error::{AppError, Code, Result};
use crate::history::{counts, Play};
use crate::origin::is_youtube;
use crate::stream::{CachedResolver, MaxState, StreamInfo, StreamResolver};

pub use live::Live;

pub const ORIGIN: &str = "https://music.youtube.com";
/// Opus first, then AAC: the two 256 kbps audio formats.
const ITAGS: [u32; 2] = [774, 141];
const TTL: Duration = Duration::from_secs(5 * 60);
const KEPT: usize = 32;
/// Songs up to this long are not reported.
const SHORTEST_SEC: u32 = 30;

/// The signed-in YouTube cookies. Never serialised outside [`Store`], never printed.
#[derive(Clone)]
pub struct Cookies(Vec<(String, String)>);

impl std::fmt::Debug for Cookies {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Cookies(redacted)")
    }
}

impl Cookies {
    /// The youtube.com cookies of a `(name, value, domain)` jar, if they are a signed-in
    /// session.
    pub fn from_jar<'a>(
        jar: impl IntoIterator<Item = (&'a str, &'a str, &'a str)>,
    ) -> Option<Self> {
        let clean = |text: &str| !text.chars().any(|c| c == ';' || c.is_control());
        let kept = Self(
            jar.into_iter()
                .filter(|(name, value, domain)| {
                    let host = domain.trim_start_matches('.');
                    (host == "youtube.com" || host.ends_with(".youtube.com"))
                        && !name.is_empty()
                        && !name.contains('=')
                        && clean(name)
                        && clean(value)
                })
                .map(|(name, value, _)| (name.to_string(), value.to_string()))
                .collect(),
        );
        kept.signed_in().then_some(kept)
    }

    fn get(&self, name: &str) -> Option<&str> {
        self.0
            .iter()
            .find(|(known, _)| known == name)
            .map(|(_, value)| value.as_str())
    }

    fn sapisid(&self) -> Option<&str> {
        self.get("SAPISID")
            .or_else(|| self.get("__Secure-3PAPISID"))
    }

    fn signed_in(&self) -> bool {
        self.sapisid().is_some() && self.get("SID").or(self.get("__Secure-3PSID")).is_some()
    }

    fn header(&self) -> String {
        let pairs: Vec<_> = self.0.iter().map(|(n, v)| format!("{n}={v}")).collect();
        pairs.join("; ")
    }

    /// The `SAPISIDHASH` value YouTube's own web player sends beside the cookies.
    fn authorization(&self, now: u64) -> String {
        [
            ("SAPISIDHASH", self.sapisid()),
            ("SAPISID1PHASH", self.get("__Secure-1PAPISID")),
            ("SAPISID3PHASH", self.get("__Secure-3PAPISID")),
        ]
        .into_iter()
        .filter_map(|(scheme, sid)| {
            let digest = Sha1::digest(format!("{now} {} {ORIGIN}", sid?).as_bytes());
            let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
            Some(format!("{scheme} {now}_{hex}"))
        })
        .collect::<Vec<_>>()
        .join(" ")
    }
}

/// Encryption tied to the user's Windows account; faked in tests.
pub trait Vault: Send + Sync {
    /// False where there is none, and then nobody can sign in.
    fn available(&self) -> bool;
    fn seal(&self, plain: &[u8]) -> Result<Vec<u8>>;
    fn open(&self, sealed: &[u8]) -> Result<Vec<u8>>;
}

/// The one file the session lives in. It is not part of a backup.
pub struct Store {
    path: PathBuf,
    vault: Box<dyn Vault>,
}

impl Store {
    pub fn new(path: PathBuf, vault: Box<dyn Vault>) -> Self {
        Self { path, vault }
    }

    pub fn supported(&self) -> bool {
        self.vault.available()
    }

    /// `None` when signed out, or when the file cannot be read by this user.
    pub fn load(&self) -> Option<Cookies> {
        if !self.supported() {
            return None;
        }
        let plain = self.vault.open(&std::fs::read(&self.path).ok()?).ok()?;
        let pairs: Vec<(String, String)> = serde_json::from_slice(&plain).ok()?;
        let cookies = Cookies(pairs);
        cookies.signed_in().then_some(cookies)
    }

    pub fn save(&self, cookies: Cookies) -> Result<()> {
        if !self.supported() {
            return Err(AppError::new(Code::Internal, "Signing in needs Windows"));
        }
        let plain = serde_json::to_vec(&cookies.0)
            .map_err(|e| AppError::new(Code::Internal, e.to_string()))?;
        let sealed = self.vault.seal(&plain)?;
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let temp = self.path.with_extension("tmp");
        std::fs::write(&temp, sealed)?;
        std::fs::rename(&temp, &self.path)?;
        Ok(())
    }

    pub fn clear(&self) -> Result<()> {
        match std::fs::remove_file(&self.path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
            _ => Ok(()),
        }
    }
}

/// Why a signed-in request gave no Premium stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Miss {
    /// YouTube did not take the session.
    Refused,
    /// This song or this account has no 256 kbps audio.
    Unavailable,
    Failed,
}

impl From<Miss> for MaxState {
    fn from(miss: Miss) -> Self {
        match miss {
            Miss::Refused => MaxState::Refused,
            Miss::Unavailable => MaxState::Unavailable,
            Miss::Failed => MaxState::Failed,
        }
    }
}

/// The signed-in resolution; faked in tests.
#[async_trait]
pub trait Source: Send + Sync {
    async fn premium(
        &self,
        cookies: &Cookies,
        video_id: &str,
    ) -> std::result::Result<StreamInfo, Miss>;

    /// Writes one listen into the account's history.
    async fn listened(&self, cookies: &Cookies, video_id: &str) -> std::result::Result<(), Miss>;
}

/// Where a `/player` answer says to report a playback. Only YouTube's own address for it is
/// taken, as the cookies go there.
fn playback_report(answer: &Value) -> std::result::Result<url::Url, Miss> {
    if logged_out(answer) {
        return Err(Miss::Refused);
    }
    answer["playbackTracking"]["videostatsPlaybackUrl"]["baseUrl"]
        .as_str()
        .and_then(|address| url::Url::parse(address).ok())
        .filter(|url| {
            url.scheme() == "https"
                && matches!(
                    url.host_str(),
                    Some("s.youtube.com" | "www.youtube.com" | "music.youtube.com")
                )
                && url.path() == "/api/stats/playback"
        })
        .ok_or(Miss::Unavailable)
}

fn logged_out(answer: &Value) -> bool {
    answer["responseContext"]["serviceTrackingParams"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|service| service["params"].as_array())
        .flatten()
        .any(|param| param["key"] == "logged_in" && param["value"] == "0")
}

/// The Premium format in a `/player` answer.
fn pick_format(answer: &Value) -> std::result::Result<StreamingFormat, Miss> {
    if logged_out(answer) {
        return Err(Miss::Refused);
    }
    if answer["playabilityStatus"]["status"] != "OK" {
        return Err(Miss::Failed);
    }
    let formats = answer["streamingData"]["adaptiveFormats"]
        .as_array()
        .ok_or(Miss::Failed)?;
    let format = ITAGS
        .iter()
        .find_map(|itag| {
            formats
                .iter()
                // The "stable volume" copy of a format has its dynamics flattened.
                .find(|f| f["itag"] == *itag && f["isDrc"] != true)
        })
        .ok_or(Miss::Unavailable)?;
    serde_json::from_value(format.clone()).map_err(|_| Miss::Failed)
}

/// Whether deciphering worked: an https googlevideo address whose `n` was rewritten.
fn solved(url: &str, raw_n: Option<&str>) -> bool {
    let Ok(url) = url::Url::parse(url) else {
        return false;
    };
    let n = url.query_pairs().find(|(k, _)| k == "n").map(|(_, v)| v);
    url.scheme() == "https"
        && url
            .host_str()
            .is_some_and(|host| host.ends_with(".googlevideo.com"))
        && match raw_n {
            Some(raw) => n.is_some_and(|n| n != raw && !n.starts_with("enhanced_except_")),
            None => true,
        }
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn itag(url: &str) -> Option<String> {
    url::Url::parse(url)
        .ok()?
        .query_pairs()
        .find(|(k, _)| k == "itag")
        .map(|(_, v)| v.into_owned())
}

#[derive(Default)]
struct Memory {
    /// Counts sign-ins and sign-outs, so an answer for an old session is not kept.
    session: u64,
    cache: HashMap<String, (Instant, StreamInfo)>,
    /// The last signed-in URLs handed out.
    issued: VecDeque<String>,
    /// The listen last written to the history: its video and when it started.
    listened: Option<(String, i64)>,
    /// YouTube did not take the session for that.
    refused: bool,
}

pub struct Max<S: Source = Live> {
    store: Arc<Store>,
    source: S,
    memory: Mutex<Memory>,
}

impl<S: Source> Max<S> {
    pub fn new(store: Arc<Store>, source: S) -> Self {
        Self {
            store,
            source,
            memory: Default::default(),
        }
    }

    pub fn store(&self) -> &Store {
        &self.store
    }

    fn memory(&self) -> MutexGuard<'_, Memory> {
        self.memory.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn sign_in(&self, cookies: Cookies) -> Result<()> {
        self.store.save(cookies)?;
        self.forget();
        Ok(())
    }

    pub fn sign_out(&self) -> Result<()> {
        let cleared = self.store.clear();
        self.forget();
        cleared
    }

    fn forget(&self) {
        let mut memory = self.memory();
        memory.session += 1;
        memory.cache.clear();
        memory.listened = None;
        memory.refused = false;
    }

    /// Whether YouTube turned the session down when a listen was last written.
    pub fn refused(&self) -> bool {
        self.memory().refused
    }

    /// Writes a listen into the account's history, once however often it is told of. It is
    /// not tried again later: a failure costs one line of history and holds nothing up.
    pub async fn listened(&self, play: &Play) {
        let track = &play.track;
        let heard = counts(play.listened_sec, track.duration_sec)
            && (track.duration_sec > SHORTEST_SEC || track.duration_sec == 0);
        if !heard || !is_youtube(&track.video_id) {
            return;
        }
        let Some(cookies) = self.store.load() else {
            return;
        };
        let this = Some((track.video_id.clone(), play.started_at));
        let session = {
            let mut memory = self.memory();
            if memory.listened == this {
                return;
            }
            memory.listened = this;
            memory.session
        };
        let answer = self.source.listened(&cookies, &track.video_id).await;
        if let Err(miss) = answer {
            tracing::info!(?miss, "a listen was not written to the YouTube history");
        }
        let mut memory = self.memory();
        if memory.session == session {
            memory.refused = answer == Err(Miss::Refused);
        }
    }

    /// Whether `url` came from a signed-in request. Such a URL stays on this computer's
    /// Player: a speaker is given an anonymous one.
    pub fn issued(&self, url: &str) -> bool {
        self.memory().issued.iter().any(|known| known == url)
    }

    async fn ask<R: StreamResolver>(
        &self,
        streams: &CachedResolver<R>,
        cookies: &Cookies,
        video_id: &str,
    ) -> std::result::Result<StreamInfo, Miss> {
        let session = self.memory().session;
        let mut stream = self.source.premium(cookies, video_id).await?;
        stream.max = Some(MaxState::Max);
        streams.remember(&stream.url, video_id);
        let mut memory = self.memory();
        memory.issued.push_back(stream.url.clone());
        if memory.issued.len() > KEPT {
            memory.issued.pop_front();
        }
        if memory.session == session {
            memory.cache.retain(|_, (at, _)| at.elapsed() < TTL);
            if memory.cache.len() >= KEPT {
                memory.cache.clear();
            }
            memory
                .cache
                .insert(video_id.to_string(), (Instant::now(), stream.clone()));
        }
        Ok(stream)
    }

    /// The Player's stream: Premium's when `on` and signed in, else the anonymous one.
    /// `fresh` means the last URL failed to play, so it is not tried a second time.
    pub async fn resolve<R: StreamResolver>(
        &self,
        streams: &CachedResolver<R>,
        on: bool,
        video_id: &str,
        fresh: bool,
    ) -> Result<StreamInfo> {
        let Some(cookies) = on.then(|| self.store.load()).flatten() else {
            return streams.resolve(video_id, fresh).await;
        };
        let miss = if fresh {
            self.memory().cache.remove(video_id);
            Miss::Failed
        } else {
            let cached = self
                .memory()
                .cache
                .get(video_id)
                .filter(|(at, _)| at.elapsed() < TTL)
                .map(|(_, stream)| stream.clone());
            if let Some(stream) = cached {
                return Ok(stream);
            }
            match self.ask(streams, &cookies, video_id).await {
                Ok(stream) => return Ok(stream),
                Err(miss) => miss,
            }
        };
        tracing::info!(video_id, ?miss, "no 256 kbps stream, playing the usual one");
        let mut stream = streams.resolve(video_id, fresh).await?;
        stream.max = Some(miss.into());
        Ok(stream)
    }

    /// A new URL for one that expired while being read. It must be the same format, as the
    /// reader carries on from a byte offset.
    pub async fn refresh<R: StreamResolver>(
        &self,
        streams: &CachedResolver<R>,
        old: &str,
    ) -> Result<String> {
        let expired = || AppError::new(Code::Stream, "The stream URL expired");
        let video = streams.video_of(old).ok_or_else(expired)?;
        if !self.issued(old) {
            return Ok(streams.resolve(&video, true).await?.url);
        }
        let cookies = self.store.load().ok_or_else(expired)?;
        let stream = self
            .ask(streams, &cookies, &video)
            .await
            .map_err(|_| expired())?;
        if itag(&stream.url) != itag(old) {
            return Err(expired());
        }
        Ok(stream.url)
    }
}
