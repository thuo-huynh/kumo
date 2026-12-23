//! Cover art through a size-limited disk cache.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use async_trait::async_trait;
use sha1::{Digest, Sha1};

use crate::error::{AppError, Code, Result};

pub const SIZES: [u32; 4] = [60, 120, 226, 544];
pub const CACHE_LIMIT: u64 = 256 * 1024 * 1024;
const MAX_IMAGE: usize = 8 * 1024 * 1024;
/// Podcasts have covers of 3000 by 3000 pixels.
const MAX_REMOTE: usize = 24 * 1024 * 1024;

#[async_trait]
pub trait Fetch: Send + Sync {
    async fn fetch(&self, url: &str) -> Result<Vec<u8>>;
}

pub struct Http(pub reqwest::Client);

#[async_trait]
impl Fetch for Http {
    async fn fetch(&self, url: &str) -> Result<Vec<u8>> {
        let network = |e: reqwest::Error| AppError::new(Code::Network, e.to_string());
        let response = self
            .0
            .get(url)
            .send()
            .await
            .map_err(network)?
            .error_for_status()
            .map_err(network)?;
        Ok(response.bytes().await.map_err(network)?.to_vec())
    }
}

/// Only YouTube's image hosts, so the scheme cannot be used to fetch anything else.
pub(crate) fn allowed(url: &str) -> bool {
    let Ok(parsed) = url::Url::parse(url) else {
        return false;
    };
    let Some(host) = parsed.host_str() else {
        return false;
    };
    parsed.scheme() == "https"
        && [".googleusercontent.com", ".ggpht.com", ".ytimg.com"]
            .iter()
            .any(|suffix| host.ends_with(suffix))
}

/// Addresses of covers in the last answers of a directory. The WebView may have these
/// fetched; the scheme cannot be used to reach anything else.
#[derive(Default)]
pub struct Shown(std::sync::Mutex<std::collections::VecDeque<String>>);

impl Shown {
    const MOST: usize = 500;

    pub fn add<'a>(&self, urls: impl IntoIterator<Item = &'a String>) {
        let mut shown = self.0.lock().unwrap_or_else(|e| e.into_inner());
        shown.extend(urls.into_iter().cloned());
        let over = shown.len().saturating_sub(Self::MOST);
        shown.drain(..over);
    }

    pub fn has(&self, url: &str) -> bool {
        let shown = self.0.lock().unwrap_or_else(|e| e.into_inner());
        shown.iter().any(|known| known == url)
    }
}

/// Asks Google's image host for the wanted size; other URLs are left alone.
pub fn sized(url: &str, size: u32) -> String {
    match url.split_once("=w") {
        Some((base, _)) => format!("{base}=w{size}-h{size}-l90-rj"),
        None => url.to_string(),
    }
}

pub struct CoverCache<F> {
    dir: PathBuf,
    /// Covers of downloads, which no limit applies to.
    kept: PathBuf,
    limit: u64,
    fetch: F,
}

impl<F: Fetch> CoverCache<F> {
    pub fn new(dir: PathBuf, limit: u64, fetch: F) -> Self {
        let kept = dir.with_file_name("kept-images");
        Self {
            dir,
            kept,
            limit,
            fetch,
        }
    }

    /// How much disk the covers take, those of downloads included.
    pub fn bytes(&self) -> u64 {
        [&self.dir, &self.kept]
            .into_iter()
            .filter_map(|dir| std::fs::read_dir(dir).ok())
            .flat_map(|entries| entries.flatten())
            .filter_map(|entry| Some(entry.metadata().ok()?.len()))
            .sum()
    }

    pub async fn get(&self, url: &str, size: u32) -> Result<Vec<u8>> {
        if !allowed(url) || !SIZES.contains(&size) {
            return Err(AppError::new(Code::InvalidInput, "Unsupported cover URL"));
        }
        let wanted = sized(url, size);
        let path = self.dir.join(name(&wanted));
        if let Ok(bytes) = tokio::fs::read(&path).await {
            return Ok(bytes);
        }
        let bytes = match self.fetch.fetch(&wanted).await {
            Ok(bytes) => bytes,
            // Without a network, a download still has its cover, in the one size kept.
            Err(e) => return tokio::fs::read(self.kept(url)).await.map_err(|_| e),
        };
        if image::guess_format(&bytes).is_err() || bytes.len() > MAX_IMAGE {
            return Err(AppError::new(Code::Parse, "Cover is not an image"));
        }
        // A cache that cannot be written still serves the image.
        if tokio::fs::create_dir_all(&self.dir).await.is_ok()
            && tokio::fs::write(&path, &bytes).await.is_ok()
        {
            evict(&self.dir, self.limit);
        }
        Ok(bytes)
    }

    /// A picture made on this computer, such as one out of a music file, at the wanted size.
    /// `key` stands for the picture and changes when it does.
    pub fn made(
        &self,
        key: &str,
        size: u32,
        make: impl FnOnce() -> Result<Vec<u8>>,
    ) -> Result<Vec<u8>> {
        if !SIZES.contains(&size) {
            return Err(AppError::new(Code::InvalidInput, "Unsupported cover size"));
        }
        let path = self.dir.join(name(&format!("{key} {size}")));
        if let Ok(bytes) = std::fs::read(&path) {
            return Ok(bytes);
        }
        let broken = |e: image::ImageError| AppError::new(Code::Parse, e.to_string());
        let mut bytes = Vec::new();
        // JPEG has no transparency, so what is see-through is dropped.
        image::load_from_memory(&make()?)
            .map_err(broken)?
            .thumbnail(size, size)
            .to_rgb8()
            .write_to(
                &mut std::io::Cursor::new(&mut bytes),
                image::ImageFormat::Jpeg,
            )
            .map_err(broken)?;
        if std::fs::create_dir_all(&self.dir).is_ok() && std::fs::write(&path, &bytes).is_ok() {
            evict(&self.dir, self.limit);
        }
        Ok(bytes)
    }

    /// A cover from any host, made small here: only YouTube's sends the size asked for.
    /// The caller has checked that the address is one Kumo was given for a cover.
    pub async fn from_web(&self, url: &str, size: u32) -> Result<Vec<u8>> {
        if let Ok(bytes) = std::fs::read(self.dir.join(name(&format!("{url} {size}")))) {
            return Ok(bytes);
        }
        let bytes = match self.fetch.fetch(url).await {
            Ok(bytes) if bytes.len() <= MAX_REMOTE => bytes,
            Ok(_) => return Err(AppError::new(Code::Parse, "Cover is too large")),
            Err(e) => return tokio::fs::read(self.kept(url)).await.map_err(|_| e),
        };
        self.made(url, size, || Ok(bytes))
    }

    fn kept(&self, url: &str) -> PathBuf {
        self.kept.join(name(&sized(url, SIZES[3])))
    }

    /// Keeps a cover until `keep_only` leaves it out.
    pub async fn keep(&self, url: &str) -> Result<()> {
        let path = self.kept(url);
        if !path.is_file() {
            let bytes = if allowed(url) {
                self.get(url, SIZES[3]).await?
            } else {
                self.from_web(url, SIZES[3]).await?
            };
            tokio::fs::create_dir_all(&self.kept).await?;
            tokio::fs::write(path, bytes).await?;
        }
        Ok(())
    }

    pub fn keep_only(&self, urls: &HashSet<String>) {
        let wanted: HashSet<PathBuf> = urls.iter().map(|url| self.kept(url)).collect();
        for entry in std::fs::read_dir(&self.kept)
            .into_iter()
            .flatten()
            .flatten()
        {
            if !wanted.contains(&entry.path()) {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
}

fn name(url: &str) -> String {
    Sha1::digest(url.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// Removes the oldest files until the folder fits in `limit`.
fn evict(dir: &Path, limit: u64) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut files: Vec<(SystemTime, u64, PathBuf)> = entries
        .flatten()
        .filter_map(|entry| {
            let meta = entry.metadata().ok()?;
            Some((meta.modified().ok()?, meta.len(), entry.path()))
        })
        .collect();
    let mut total: u64 = files.iter().map(|f| f.1).sum();
    files.sort();
    for (_, length, path) in files {
        if total <= limit {
            break;
        }
        if std::fs::remove_file(path).is_ok() {
            total -= length;
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    const PNG: &[u8] = b"\x89PNG\r\n\x1a\n0000";
    const URL: &str = "https://lh3.googleusercontent.com/abc=w60-h60-l90-rj";

    #[derive(Default)]
    struct Fake(AtomicUsize);

    #[async_trait]
    impl Fetch for Fake {
        async fn fetch(&self, url: &str) -> Result<Vec<u8>> {
            self.0.fetch_add(1, Ordering::SeqCst);
            if url.contains("broken") {
                return Err(AppError::new(Code::Network, "offline"));
            }
            Ok(PNG.to_vec())
        }
    }

    #[tokio::test]
    async fn second_request_comes_from_disk() {
        let dir = tempfile::tempdir().unwrap();
        let cache = CoverCache::new(dir.path().into(), 1000, Fake::default());
        assert_eq!(cache.get(URL, 226).await.unwrap(), PNG);
        assert_eq!(cache.get(URL, 226).await.unwrap(), PNG);
        assert_eq!(cache.fetch.0.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn evicts_the_oldest_past_the_limit() {
        let dir = tempfile::tempdir().unwrap();
        let cache = CoverCache::new(dir.path().into(), PNG.len() as u64 * 2, Fake::default());
        for size in [60, 120, 226] {
            cache.get(URL, size).await.unwrap();
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 2);
        cache.get(URL, 60).await.unwrap();
        assert_eq!(cache.fetch.0.load(Ordering::SeqCst), 4);
    }

    #[tokio::test]
    async fn a_downloads_cover_is_there_without_a_network() {
        #[derive(Default)]
        struct Lost(std::sync::atomic::AtomicBool);
        #[async_trait]
        impl Fetch for Lost {
            async fn fetch(&self, _: &str) -> Result<Vec<u8>> {
                if self.0.load(Ordering::SeqCst) {
                    return Err(AppError::new(Code::Network, "offline"));
                }
                Ok(PNG.to_vec())
            }
        }
        let dir = tempfile::tempdir().unwrap();
        let cache = CoverCache::new(dir.path().join("images"), 1000, Lost::default());
        cache.keep(URL).await.unwrap();
        cache.fetch.0.store(true, Ordering::SeqCst);
        cache.keep_only(&[URL.to_string()].into());
        assert_eq!(cache.get(URL, 60).await.unwrap(), PNG);
        cache.keep_only(&HashSet::new());
        assert!(cache.get(URL, 60).await.is_err());
    }

    #[test]
    fn a_picture_from_a_file_is_made_small_once() {
        let dir = tempfile::tempdir().unwrap();
        let cache = CoverCache::new(dir.path().join("images"), 100_000, Fake::default());
        let icon = || Ok(include_bytes!("../icons/128x128@2x.png").to_vec());
        let small = cache.made("local:a?1", 60, icon).unwrap();
        assert_eq!(image::load_from_memory(&small).unwrap().width(), 60);
        let again = cache.made("local:a?1", 60, || panic!("made twice"));
        assert_eq!(again.unwrap(), small);
        assert!(cache.made("local:a?1", 61, icon).is_err());
        assert!(cache.made("local:b?1", 60, || Ok(vec![1])).is_err());
    }

    #[tokio::test]
    async fn rejects_other_hosts_and_reports_failures() {
        let dir = tempfile::tempdir().unwrap();
        let cache = CoverCache::new(dir.path().into(), 1000, Fake::default());
        for url in [
            "http://lh3.googleusercontent.com/a",
            "https://evil.test/a",
            "nonsense",
        ] {
            assert_eq!(
                cache.get(url, 60).await.unwrap_err().code,
                Code::InvalidInput
            );
        }
        let broken = "https://i.ytimg.com/broken";
        assert_eq!(cache.get(broken, 60).await.unwrap_err().code, Code::Network);
    }

    #[test]
    fn rewrites_the_size() {
        assert_eq!(
            sized(URL, 544),
            "https://lh3.googleusercontent.com/abc=w544-h544-l90-rj"
        );
        assert_eq!(
            sized("https://i.ytimg.com/a.jpg", 60),
            "https://i.ytimg.com/a.jpg"
        );
    }
}
