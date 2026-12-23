//! Reading from hosts Kumo does not know: feeds, what they link to, and their audio.
//! Episodes sit behind chains of redirects, on servers that do not all serve ranges.

use std::sync::Mutex;
use std::time::Duration;

use async_trait::async_trait;
use reqwest::{Client, Response, StatusCode};

use crate::engine::media::{FetchError, Part};
use crate::error::{AppError, Code, Result};
use crate::files::Audio;

/// The longest feeds, with full notes for every episode, come to some 20 MB.
const MOST_TEXT: usize = 40 * 1024 * 1024;

/// Hosts turn away clients without a name.
const AGENT: &str = concat!("Kumo/", env!("CARGO_PKG_VERSION"));

pub fn client() -> Result<Client> {
    Client::builder()
        .user_agent(AGENT)
        .connect_timeout(Duration::from_secs(10))
        .read_timeout(Duration::from_secs(20))
        .build()
        .map_err(|e| AppError::new(Code::Internal, e.to_string()))
}

pub async fn text(client: &Client, address: &str) -> Result<String> {
    body(client.get(address)).await
}

pub async fn body(request: reqwest::RequestBuilder) -> Result<String> {
    let network = |e: reqwest::Error| AppError::new(Code::Network, e.without_url().to_string());
    let mut response = request.send().await.map_err(network)?;
    if response.status().is_client_error() {
        let message = format!("The server answered {}", response.status());
        return Err(AppError::new(Code::NotFound, message));
    }
    response = response.error_for_status().map_err(network)?;
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(network)? {
        bytes.extend_from_slice(&chunk);
        if bytes.len() > MOST_TEXT {
            return Err(AppError::new(Code::Parse, "This is too large"));
        }
    }
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

fn length(response: &Response, name: &str) -> Option<u64> {
    let value = response.headers().get(name)?.to_str().ok()?;
    value.rsplit('/').next()?.parse().ok()
}

/// Bytes of a file, and the address it was found at in the end.
pub async fn part(
    client: &Client,
    address: &str,
    start: u64,
    len: u64,
) -> std::result::Result<(Part, String), FetchError> {
    let network = |e: reqwest::Error| FetchError::Network(e.without_url().to_string());
    let last = start + len.max(1) - 1;
    let mut response = client
        .get(address)
        .header("Range", format!("bytes={start}-{last}"))
        .send()
        .await
        .map_err(network)?;
    let status = response.status();
    let whole = match status {
        StatusCode::PARTIAL_CONTENT => false,
        StatusCode::OK => true,
        StatusCode::FORBIDDEN | StatusCode::GONE | StatusCode::NOT_FOUND => {
            return Err(FetchError::Expired)
        }
        StatusCode::TOO_MANY_REQUESTS => return Err(FetchError::Network(status.to_string())),
        _ if status.is_server_error() => return Err(FetchError::Network(status.to_string())),
        _ => return Err(FetchError::Failed(format!("The server answered {status}"))),
    };
    let from = if whole {
        "content-length"
    } else {
        "content-range"
    };
    let total = length(&response, from)
        .ok_or_else(|| FetchError::Failed("The server does not say how long this is".into()))?;
    let found = response.url().to_string();
    // A server without ranges sends all of it: what comes before is let go by.
    let mut skip = if whole { start } else { 0 };
    let mut bytes = Vec::new();
    while (bytes.len() as u64) < len {
        let Some(chunk) = response.chunk().await.map_err(network)? else {
            break;
        };
        let past = skip.min(chunk.len() as u64);
        skip -= past;
        bytes.extend_from_slice(&chunk[past as usize..]);
    }
    bytes.truncate(len as usize);
    Ok((Part { bytes, total }, found))
}

/// An episode heard as it is fetched.
pub struct Remote {
    client: Client,
    address: String,
    mime: String,
    found: Mutex<Option<Place>>,
}

/// Where the redirects led, and what every answer to a player starts with asking for: the
/// length, and the first byte.
#[derive(Clone)]
struct Place {
    address: String,
    total: u64,
    first: Option<u8>,
}

impl Remote {
    pub fn new(client: Client, address: String, mime: String) -> Self {
        Self {
            client,
            address,
            mime,
            found: Mutex::default(),
        }
    }

    fn found(&self) -> std::sync::MutexGuard<'_, Option<Place>> {
        self.found.lock().unwrap_or_else(|e| e.into_inner())
    }
}

#[async_trait]
impl Audio for Remote {
    fn mime(&self) -> String {
        self.mime.clone()
    }

    async fn read(&self, start: u64, len: u64) -> std::result::Result<Part, FetchError> {
        let known = self.found().clone();
        if let Some(place) = known {
            if let (0, 1, Some(first)) = (start, len, place.first) {
                return Ok(Part {
                    bytes: vec![first],
                    total: place.total,
                });
            }
            match part(&self.client, &place.address, start, len).await {
                // The address at the end of the redirects was only good for a while.
                Err(FetchError::Expired) => *self.found() = None,
                other => return other.map(|(part, _)| part),
            }
        }
        let (part, address) = part(&self.client, &self.address, start, len).await?;
        *self.found() = Some(Place {
            address,
            total: part.total,
            first: part.bytes.first().copied().filter(|_| start == 0),
        });
        Ok(part)
    }
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::sync::Arc;

    use super::*;

    const BODY: &[u8] = b"0123456789";

    /// `/go` leads to `/file`, which works twice and is then gone until asked for anew;
    /// `/whole` knows no ranges.
    fn server() -> (String, Arc<AtomicU32>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let led = Arc::new(AtomicU32::new(0));
        let count = led.clone();
        std::thread::spawn(move || {
            let mut served = 0;
            for mut client in listener.incoming().flatten() {
                let mut request = [0; 2048];
                let n = client.read(&mut request).unwrap_or(0);
                let request = String::from_utf8_lossy(&request[..n]).to_lowercase();
                let range = request.split("bytes=").nth(1).and_then(|r| {
                    let (a, b) = r.lines().next()?.split_once('-')?;
                    Some((a.parse::<usize>().ok()?, b.trim().parse::<usize>().ok()?))
                });
                let (a, b) = range.unwrap_or((0, 9));
                let mut body: &[u8] = &[];
                let head = if request.starts_with("get /go") {
                    count.fetch_add(1, Ordering::SeqCst);
                    served = 0;
                    "302 Found\r\nLocation: /file".to_string()
                } else if request.starts_with("get /whole") {
                    body = BODY;
                    "200 OK".to_string()
                } else if served == 2 {
                    "410 Gone".to_string()
                } else {
                    served += 1;
                    let b = b.min(9);
                    body = &BODY[a..=b];
                    format!("206 Partial Content\r\nContent-Range: bytes {a}-{b}/10")
                };
                let _ = client.write_all(
                    format!(
                        "HTTP/1.1 {head}\r\nConnection: close\r\nContent-Length: {}\r\n\r\n",
                        body.len()
                    )
                    .as_bytes(),
                );
                let _ = client.write_all(body);
            }
        });
        (address, led)
    }

    #[tokio::test]
    async fn follows_the_redirects_once_and_again_when_they_wear_out() {
        let (base, led) = server();
        let client = Client::builder().no_proxy().build().unwrap();
        let remote = Remote::new(client, format!("{base}/go"), "audio/mpeg".into());
        let first = remote.read(0, 1).await.ok().unwrap();
        assert_eq!((first.bytes.as_slice(), first.total), (&b"0"[..], 10));
        for start in [2, 6] {
            let part = remote.read(start, 3).await.ok().unwrap();
            assert_eq!(part.bytes, BODY[start as usize..start as usize + 3]);
        }
        assert_eq!(led.load(Ordering::SeqCst), 2);
        assert_eq!(remote.read(8, 5).await.ok().unwrap().bytes, b"89");
    }

    #[tokio::test]
    async fn a_server_without_ranges_still_serves_the_middle() {
        let (base, _) = server();
        let client = Client::builder().no_proxy().build().unwrap();
        let (part, _) = part(&client, &format!("{base}/whole"), 4, 3)
            .await
            .ok()
            .unwrap();
        assert_eq!((part.bytes.as_slice(), part.total), (&b"456"[..], 10));
        assert_eq!(
            text(&client, &format!("{base}/whole")).await.unwrap(),
            "0123456789"
        );
    }
}
