//! The sound of a Station as it comes, handed to the WebView piece by piece. An audio element
//! with the address itself first gathers some 130 KB, which live radio takes 10 to 30
//! seconds to send.

use std::time::Duration;

use reqwest::{Client, Response};

use crate::error::{AppError, Code, Result};

/// Waits before asking again after the server hung up.
const RETRIES: [Duration; 4] = [
    Duration::ZERO,
    Duration::from_secs(1),
    Duration::from_secs(3),
    Duration::from_secs(8),
];

pub async fn open(client: &Client, url: &str) -> Result<Response> {
    let network = |e: reqwest::Error| AppError::new(Code::Network, e.without_url().to_string());
    let response = client.get(url).send().await.map_err(network)?;
    response.error_for_status().map_err(network)
}

/// The type to give a `SourceBuffer`; `None` for what it cannot be fed with.
pub fn mime(response: &Response) -> Option<&'static str> {
    let kind = response.headers().get("content-type")?.to_str().ok()?;
    let kind = kind.split(';').next()?.trim().to_ascii_lowercase();
    match kind.as_str() {
        "audio/mpeg" | "audio/mp3" | "audio/x-mpeg" => Some("audio/mpeg"),
        "audio/aac" | "audio/aacp" | "audio/x-aac" => Some("audio/aac"),
        _ => None,
    }
}

/// Gives every piece to `give` until it answers false. Returns when the Station stays away.
pub async fn relay(
    client: &Client,
    url: &str,
    mut response: Option<Response>,
    mut give: impl FnMut(Vec<u8>) -> bool,
) {
    let mut failures = 0;
    loop {
        if let Some(open) = &mut response {
            while let Ok(Some(piece)) = open.chunk().await {
                if !give(piece.to_vec()) {
                    return;
                }
                failures = 0;
            }
        }
        let Some(delay) = RETRIES.get(failures) else {
            return;
        };
        failures += 1;
        tokio::time::sleep(*delay).await;
        response = open(client, url).await.ok();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};

    #[tokio::test]
    async fn goes_on_when_the_server_hangs_up_and_stops_when_told() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            for mut client in listener.incoming().flatten() {
                let _ = client.read(&mut [0; 2048]);
                let _ = client.write_all(
                    b"HTTP/1.1 200 OK\r\nContent-Type: Audio/AACP; x=1\r\nConnection: close\r\n\r\nabc",
                );
            }
        });
        let client = Client::builder().no_proxy().build().unwrap();
        let response = open(&client, &url).await.unwrap();
        assert_eq!(mime(&response), Some("audio/aac"));
        let mut heard = Vec::new();
        relay(&client, &url, Some(response), |piece| {
            heard.extend(piece);
            heard.len() < 9
        })
        .await;
        assert_eq!(heard, b"abcabcabc");
    }
}
