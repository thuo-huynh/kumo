//! Resolves a video id to a playable audio URL. Audio bytes are never stored.

use std::collections::HashMap;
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
}

#[async_trait]
pub trait StreamResolver: Send + Sync {
    async fn resolve(&self, video_id: &str) -> Result<StreamInfo>;
}

#[derive(Default)]
pub struct InnertubeResolver {
    client: OnceCell<Innertube>,
}

fn map_error(error: InnertubeError) -> AppError {
    let code = match error {
        InnertubeError::Network(_) => Code::Network,
        _ => Code::Stream,
    };
    AppError::new(code, error.to_string())
}

#[async_trait]
impl StreamResolver for InnertubeResolver {
    async fn resolve(&self, video_id: &str) -> Result<StreamInfo> {
        let client = self
            .client
            .get_or_try_init(|| async { Innertube::new().await.map_err(map_error) })
            .await?;
        let format = client
            .get_streaming_data(video_id, &FormatFilter::default())
            .await
            .map_err(map_error)?;
        Ok(StreamInfo {
            url: format
                .url
                .ok_or_else(|| AppError::new(Code::Stream, "No playable audio URL"))?,
            mime_type: format.mime_type,
            bitrate: Some(format.bitrate),
        })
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
}

impl<R: StreamResolver> CachedResolver<R> {
    pub fn new(inner: R, ttl: Duration, capacity: usize) -> Self {
        Self {
            inner,
            ttl,
            capacity,
            entries: Mutex::new(HashMap::new()),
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

    /// `fresh` skips a cached URL, for retrying after playback failed.
    pub async fn resolve(&self, video_id: &str, fresh: bool) -> Result<StreamInfo> {
        let cell = self.cell(video_id, fresh);
        cell.get_or_try_init(|| self.inner.resolve(video_id))
            .await
            .cloned()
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
            })
        }
    }

    fn cached(ttl: u64, capacity: usize) -> CachedResolver<Fake> {
        CachedResolver::new(Fake::default(), Duration::from_millis(ttl), capacity)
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
    async fn fresh_skips_the_cache() {
        let cache = cached(1000, 4);
        cache.resolve("a", false).await.unwrap();
        assert_eq!(cache.resolve("a", true).await.unwrap().url, "a#1");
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
