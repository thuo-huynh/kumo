//! Audio bytes over HTTP Range requests. The client follows the proxy like every other
//! one in Kumo: through the relay when the user set one, else the Windows proxy.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use reqwest::StatusCode;

use super::media::{FetchError, Network, Part};
use crate::error::{AppError, Code, Result};
use crate::files::Audio;

pub type NewUrl = Pin<Box<dyn Future<Output = Result<String>> + Send>>;

pub struct Http {
    client: reqwest::Client,
    runtime: tokio::runtime::Handle,
    /// Another URL for the audio an old one served.
    refresh: Box<dyn Fn(String) -> NewUrl + Send + Sync>,
    /// The audio behind Kumo's own addresses.
    local: Local,
}

type Local = Box<dyn Fn(&str) -> Option<Arc<dyn Audio>> + Send + Sync>;

impl Http {
    pub fn new(
        client: reqwest::Client,
        runtime: tokio::runtime::Handle,
        refresh: impl Fn(String) -> NewUrl + Send + Sync + 'static,
    ) -> Self {
        Self {
            client,
            runtime,
            refresh: Box::new(refresh),
            local: Box::new(|_| None),
        }
    }

    /// Also reads Kumo's own addresses, through `local`.
    pub fn with_local(
        self,
        local: impl Fn(&str) -> Option<Arc<dyn Audio>> + Send + Sync + 'static,
    ) -> Self {
        Self {
            local: Box::new(local),
            ..self
        }
    }

    pub fn client() -> Result<reqwest::Client> {
        reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(20))
            .redirect(crate::remote::media_redirects())
            .build()
            .map_err(|e| AppError::new(Code::Internal, e.to_string()))
    }
}

/// The whole length out of `bytes 0-99/1000`.
fn total(content_range: &str) -> Option<u64> {
    content_range.rsplit_once('/')?.1.parse().ok()
}

pub(crate) async fn get(
    client: &reqwest::Client,
    url: &str,
    start: u64,
    len: u64,
) -> std::result::Result<Part, FetchError> {
    // The URL is a credential of sorts, so it stays out of messages.
    let network = |e: reqwest::Error| FetchError::Network(e.without_url().to_string());
    let response = client
        .get(url)
        .header("Range", format!("bytes={start}-{}", start + len - 1))
        .send()
        .await
        .map_err(network)?;
    let status = response.status();
    let range = response
        .headers()
        .get("content-range")
        .and_then(|value| value.to_str().ok())
        .and_then(total);
    match status {
        StatusCode::PARTIAL_CONTENT => {
            let total =
                range.ok_or_else(|| FetchError::Failed("No length in the answer".into()))?;
            let bytes = response.bytes().await.map_err(network)?.to_vec();
            Ok(Part { bytes, total })
        }
        StatusCode::FORBIDDEN | StatusCode::GONE => Err(FetchError::Expired),
        StatusCode::TOO_MANY_REQUESTS => Err(FetchError::Network(status.to_string())),
        status if status.is_server_error() => Err(FetchError::Network(status.to_string())),
        status => Err(FetchError::Failed(format!(
            "The media server answered {status}"
        ))),
    }
}

impl Network for Http {
    fn fetch(&self, url: &str, start: u64, len: u64) -> std::result::Result<Part, FetchError> {
        if crate::files::id_of(url).is_some() {
            let gone = || FetchError::Failed("The audio is not here any more".into());
            let audio = (self.local)(url).ok_or_else(gone)?;
            return self.runtime.block_on(audio.read(start, len));
        }
        self.runtime.block_on(get(&self.client, url, start, len))
    }

    fn refresh(&self, url: &str) -> Result<String> {
        self.runtime.block_on((self.refresh)(url.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};

    /// Answers each request with the status its path names.
    fn server() -> String {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            for mut client in listener.incoming().flatten() {
                let mut request = [0; 2048];
                let n = client.read(&mut request).unwrap_or(0);
                let request = String::from_utf8_lossy(&request[..n]).to_lowercase();
                let status = request.split(['/', ' ']).nth(2).unwrap_or("");
                let answer = if status == "206" && request.contains("range: bytes=2-5") {
                    "206 Partial Content\r\nContent-Range: bytes 2-5/10\r\nContent-Length: 4\r\n\r\ncdef"
                        .to_string()
                } else if status == "302" {
                    "302 Found\r\nLocation: /206\r\nContent-Length: 0\r\n\r\n".to_string()
                } else {
                    format!("{status} X\r\nContent-Length: 0\r\n\r\n")
                };
                // One request per connection, so the client must not keep it for the next.
                let answer = answer.replacen("\r\n", "\r\nConnection: close\r\n", 1);
                let _ = client.write_all(format!("HTTP/1.1 {answer}").as_bytes());
            }
        });
        address
    }

    #[test]
    fn asks_for_a_range_and_tells_an_expired_url_from_a_network_fault() {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let http = Http::new(client, runtime.handle().clone(), |url| {
            Box::pin(async move { Ok(format!("{url}?again")) })
        });
        let base = server();
        let fetch = |status: &str| http.fetch(&format!("{base}/{status}"), 2, 4);
        let part = fetch("206").unwrap();
        assert_eq!((part.bytes.as_slice(), part.total), (&b"cdef"[..], 10));
        for status in ["403", "410"] {
            assert!(matches!(fetch(status), Err(FetchError::Expired)));
        }
        for status in ["429", "503"] {
            assert!(matches!(fetch(status), Err(FetchError::Network(_))));
        }
        assert!(matches!(fetch("404"), Err(FetchError::Failed(_))));
        assert_eq!(http.refresh("u").unwrap(), "u?again");
    }

    #[test]
    fn does_not_follow_a_redirect_off_the_media_hosts() {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let http = Http::new(Http::client().unwrap(), runtime.handle().clone(), |url| {
            Box::pin(async move { Ok(url) })
        });
        let answer = http.fetch(&format!("{}/302", server()), 2, 4);
        assert!(matches!(answer, Err(FetchError::Failed(_))));
    }

    #[test]
    fn a_file_on_this_computer_is_read_like_a_stream() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.webm");
        std::fs::write(&path, b"0123456789").unwrap();
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let http = Http::new(Http::client().unwrap(), runtime.handle().clone(), |old| {
            Box::pin(async { Ok(old) })
        })
        .with_local(move |url| {
            (crate::files::id_of(url)? == "a").then(|| -> Arc<dyn Audio> {
                Arc::new(crate::files::OnDisk {
                    path: path.clone(),
                    mime: "audio/webm".into(),
                })
            })
        });
        let part = http.fetch(&crate::files::url("a"), 8, 100).ok().unwrap();
        assert_eq!((part.bytes.as_slice(), part.total), (&b"89"[..], 10));
        assert!(matches!(
            http.fetch(&crate::files::url("b"), 0, 1),
            Err(FetchError::Failed(_))
        ));
    }
}
