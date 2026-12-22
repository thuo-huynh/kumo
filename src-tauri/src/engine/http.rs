//! Audio bytes over HTTP Range requests. The client follows the proxy like every other
//! one in Kumo: through the relay when the user set one, else the Windows proxy.

use std::future::Future;
use std::pin::Pin;
use std::time::Duration;

use reqwest::StatusCode;

use super::media::{FetchError, Network, Part};
use crate::error::{AppError, Code, Result};

pub type NewUrl = Pin<Box<dyn Future<Output = Result<String>> + Send>>;

pub struct Http {
    client: reqwest::Client,
    runtime: tokio::runtime::Handle,
    /// Another URL for the audio an old one served.
    refresh: Box<dyn Fn(String) -> NewUrl + Send + Sync>,
}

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
        }
    }

    pub fn client() -> Result<reqwest::Client> {
        reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(20))
            .build()
            .map_err(|e| AppError::new(Code::Internal, e.to_string()))
    }
}

/// The whole length out of `bytes 0-99/1000`.
fn total(content_range: &str) -> Option<u64> {
    content_range.rsplit_once('/')?.1.parse().ok()
}

async fn get(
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
        self.runtime.block_on(get(&self.client, url, start, len))
    }

    fn refresh(&self, url: &str) -> Result<String> {
        self.runtime.block_on((self.refresh)(url.to_string()))
    }
}
