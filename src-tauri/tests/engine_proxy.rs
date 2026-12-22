//! Audio bytes go through the configured proxy. Alone in its file: the app points its
//! HTTP clients at the relay with environment variables, and so does this.

use std::sync::mpsc::{channel, Sender};

use kumo_lib::engine::http::Http;
use kumo_lib::engine::media::{FetchError, Network};
use kumo_lib::proxy::{parse, Relay};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

async fn listen() -> (TcpListener, u16) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    (listener, port)
}

/// Says which host it was asked to reach, then hangs up.
async fn http_proxy(asked: Sender<String>) -> u16 {
    let (listener, port) = listen().await;
    tokio::spawn(async move {
        loop {
            let (mut client, _) = listener.accept().await.unwrap();
            let mut head = Vec::new();
            while !head.ends_with(b"\r\n\r\n") {
                head.push(client.read_u8().await.unwrap());
            }
            let head = String::from_utf8_lossy(&head);
            let host = head.split_whitespace().nth(1).unwrap().to_string();
            let _ = asked.send(format!("http {host}"));
            let _ = client.write_all(b"HTTP/1.1 200 OK\r\n\r\n").await;
        }
    });
    port
}

async fn socks_proxy(asked: Sender<String>) -> u16 {
    let (listener, port) = listen().await;
    tokio::spawn(async move {
        loop {
            let (mut client, _) = listener.accept().await.unwrap();
            let mut hello = [0; 3];
            client.read_exact(&mut hello).await.unwrap();
            client.write_all(&[5, 0]).await.unwrap();
            let mut request = [0; 5];
            client.read_exact(&mut request).await.unwrap();
            let mut rest = vec![0; usize::from(request[4]) + 2];
            client.read_exact(&mut rest).await.unwrap();
            let host = String::from_utf8_lossy(&rest[..rest.len() - 2]);
            let _ = asked.send(format!("socks {host}"));
            let _ = client.write_all(&[5, 0, 0, 1, 0, 0, 0, 0, 0, 0]).await;
        }
    });
    port
}

#[test]
fn audio_requests_go_through_the_http_or_socks5_proxy() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let (sender, asked) = channel();
    let (relay, address, http, socks) = runtime.block_on(async {
        let http = http_proxy(sender.clone()).await;
        let socks = socks_proxy(sender).await;
        let relay = Relay::new(parse(&format!("http://127.0.0.1:{http}")).unwrap());
        let (listener, port) = listen().await;
        tokio::spawn(relay.clone().serve(listener));
        (relay, format!("http://127.0.0.1:{port}"), http, socks)
    });
    for name in ["HTTP_PROXY", "HTTPS_PROXY", "ALL_PROXY"] {
        std::env::set_var(name, &address);
    }
    std::env::set_var("NO_PROXY", "localhost,127.0.0.1");
    let network = Http::new(Http::client().unwrap(), runtime.handle().clone(), |url| {
        Box::pin(async move { Ok(url) })
    });
    for upstream in [
        format!("http://127.0.0.1:{http}"),
        format!("socks5://127.0.0.1:{socks}"),
    ] {
        relay.set(parse(&upstream).unwrap());
        let result = network.fetch("https://audio.invalid/videoplayback", 0, 10);
        // The fake hangs up, so the request fails; it never goes around the proxy.
        assert!(matches!(result, Err(FetchError::Network(_))));
    }
    assert_eq!(asked.try_recv().unwrap(), "http audio.invalid:443");
    assert!(asked.try_iter().any(|a| a == "socks audio.invalid"));
}
