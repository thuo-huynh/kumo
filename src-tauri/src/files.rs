//! Audio that is already on this computer, under an address both engines can play:
//! `kumo-audio://localhost/<id>`. The address holds an id, never a path, so nothing but the
//! files Kumo knows about can be asked for (ADR-0023).

use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use async_trait::async_trait;
use percent_encoding::{percent_decode_str, utf8_percent_encode, NON_ALPHANUMERIC};
use tauri::http::{header, Response};

use crate::engine::media::{FetchError, Part};

pub const SCHEME: &str = "kumo-audio";
/// The most of a file one answer holds; the WebView asks again for the rest.
const MOST: u64 = 2 * 1024 * 1024;

/// How WebView2 spells a scheme of the app's own.
const ON_WINDOWS: &str = "http://kumo-audio.localhost/";
const ELSEWHERE: &str = "kumo-audio://localhost/";

#[derive(Debug, Clone, PartialEq)]
pub struct OnDisk {
    pub path: PathBuf,
    pub mime: String,
}

pub fn url(id: &str) -> String {
    let base = if cfg!(windows) { ON_WINDOWS } else { ELSEWHERE };
    format!("{base}{}", utf8_percent_encode(id, NON_ALPHANUMERIC))
}

/// The id in an address made by `url`.
pub fn id_of(url: &str) -> Option<String> {
    let rest = url
        .strip_prefix(ON_WINDOWS)
        .or_else(|| url.strip_prefix(ELSEWHERE))?;
    let id = percent_decode_str(rest.split(['?', '#']).next()?)
        .decode_utf8()
        .ok()?;
    (!id.is_empty()).then(|| id.into_owned())
}

/// Bytes `start..start + len` of a file, or fewer at its end.
pub fn read(path: &Path, start: u64, len: u64) -> Result<Part, FetchError> {
    let failed = |e: std::io::Error| FetchError::Failed(e.to_string());
    let mut file = std::fs::File::open(path).map_err(failed)?;
    let total = file.metadata().map_err(failed)?.len();
    file.seek(SeekFrom::Start(start)).map_err(failed)?;
    let mut bytes = Vec::new();
    file.take(len).read_to_end(&mut bytes).map_err(failed)?;
    Ok(Part { bytes, total })
}

/// `bytes=5-`, `bytes=5-9` or `bytes=-5` in a file of `total` bytes, as first and last byte.
fn range(header: &str, total: u64) -> Option<(u64, u64)> {
    let (from, to) = header.strip_prefix("bytes=")?.split_once('-')?;
    let end = total.checked_sub(1)?;
    let (from, to) = match (from.trim(), to.trim()) {
        ("", last) => (total.saturating_sub(last.parse().ok()?), end),
        (from, "") => (from.parse().ok()?, end),
        (from, to) => (from.parse().ok()?, to.parse::<u64>().ok()?.min(end)),
    };
    (from <= to).then_some((from, to))
}

/// Audio behind an address: a file, or something Kumo fetches as it plays.
#[async_trait]
pub trait Audio: Send + Sync {
    fn mime(&self) -> String;
    /// Bytes `start..start + len`, or fewer at the end.
    async fn read(&self, start: u64, len: u64) -> Result<Part, FetchError>;
}

#[async_trait]
impl Audio for OnDisk {
    fn mime(&self) -> String {
        self.mime.clone()
    }

    async fn read(&self, start: u64, len: u64) -> Result<Part, FetchError> {
        read(&self.path, start, len)
    }
}

/// One answer to a player that asked for `range`: status, `Content-Range`, first byte, and
/// how many bytes. `None` when there are no such bytes.
pub struct Slice {
    pub status: u16,
    pub from: u64,
    pub len: u64,
    pub total: u64,
}

impl Slice {
    pub fn content_range(&self) -> Option<String> {
        let last = (self.from + self.len).saturating_sub(1);
        (self.status == 206).then(|| format!("bytes {}-{last}/{}", self.from, self.total))
    }
}

pub fn slice(asked: Option<&str>, total: u64) -> Option<Slice> {
    let (status, (from, to)) = match asked {
        Some(asked) => (206, range(asked, total)?),
        None => (200, range("bytes=0-", total)?),
    };
    Some(Slice {
        status,
        from,
        len: to - from + 1,
        total,
    })
}

/// Answers the WebView's audio element.
pub async fn answer(asked: Option<&str>, audio: Option<Arc<dyn Audio>>) -> Response<Vec<u8>> {
    let empty = |status: u16| {
        Response::builder()
            .status(status)
            .body(Vec::new())
            .unwrap_or_default()
    };
    let Some(audio) = audio else {
        return empty(404);
    };
    let total = match audio.read(0, 1).await {
        Ok(part) => part.total,
        Err(e) => {
            tracing::warn!("local audio: {e:?}");
            return empty(502);
        }
    };
    let Some(mut slice) = slice(asked, total) else {
        return empty(416);
    };
    if slice.status == 206 {
        // A part of what was asked for, so that a long file is never held whole.
        slice.len = slice.len.min(MOST);
    }
    let bytes = match audio.read(slice.from, slice.len).await {
        Ok(part) => part.bytes,
        Err(e) => {
            tracing::warn!("local audio: {e:?}");
            return empty(502);
        }
    };
    let mut response = Response::builder()
        .status(slice.status)
        .header(header::CONTENT_TYPE, audio.mime())
        .header(header::ACCEPT_RANGES, "bytes")
        .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
        .header(header::CONTENT_LENGTH, bytes.len());
    slice.len = bytes.len() as u64;
    if let Some(range) = slice.content_range() {
        response = response.header(header::CONTENT_RANGE, range);
    }
    response.body(bytes).unwrap_or_default()
}

/// A file name Windows accepts, for `text` of any kind.
pub fn safe_name(text: &str) -> String {
    let name: String = text
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .take(120)
        .collect();
    name.trim().trim_end_matches('.').to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_carries_any_id_and_only_an_id() {
        for id in ["dQw4w9WgXcQ", "local:3f/..\\x", "pod:1:tập 2?"] {
            assert_eq!(id_of(&url(id)).as_deref(), Some(id));
        }
        assert_eq!(id_of("https://rr1.googlevideo.com/x"), None);
        assert_eq!(id_of(ELSEWHERE), None);
    }

    #[tokio::test]
    async fn ranges_are_answered_in_parts() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.webm");
        std::fs::write(&path, b"0123456789").unwrap();
        let ask = async |range: Option<&str>| {
            let file = OnDisk {
                path: path.clone(),
                mime: "audio/webm".into(),
            };
            answer(range, Some(Arc::new(file))).await
        };
        let some = ask(Some("bytes=2-4")).await;
        assert_eq!(some.status(), 206);
        assert_eq!(some.body(), b"234");
        assert_eq!(some.headers()["content-range"], "bytes 2-4/10");
        assert_eq!(ask(Some("bytes=-3")).await.body(), b"789");
        assert_eq!(ask(Some("bytes=8-99")).await.body(), b"89");
        assert_eq!(ask(Some("bytes=10-")).await.status(), 416);
        let whole = ask(None).await;
        assert_eq!((whole.status().as_u16(), whole.body().len()), (200, 10));
        assert_eq!(answer(None, None).await.status(), 404);
    }

    #[test]
    fn names_fit_windows() {
        assert_eq!(safe_name("AC/DC: Live?."), "AC_DC_ Live_");
    }
}
