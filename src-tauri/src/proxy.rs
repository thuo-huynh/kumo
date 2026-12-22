//! The user's proxy. Everything that reaches the network is pointed at a relay on
//! 127.0.0.1, which speaks to the proxy: HTTP or SOCKS5, with or without a password.
//! The crates that talk to YouTube take no proxy setting and the WebView cannot send a
//! proxy password, so neither could be configured directly.

use std::sync::{Arc, RwLock};
use std::time::Duration;

use base64::Engine;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio_socks::tcp::Socks5Stream;
use url::Url;

use crate::error::{AppError, Code, Result};

/// The Settings value that ignores the Windows proxy as well.
pub const DIRECT: &str = "direct";
const TIMEOUT: Duration = Duration::from_secs(15);

#[derive(Clone, PartialEq, Eq)]
pub enum Scheme {
    Http,
    Socks5,
}

#[derive(Clone, PartialEq, Eq)]
pub enum Upstream {
    Direct,
    Proxy {
        scheme: Scheme,
        host: String,
        port: u16,
        auth: Option<(String, String)>,
    },
}

// By hand, so a password can never reach a log.
impl std::fmt::Debug for Upstream {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Upstream::Direct => f.write_str("direct"),
            Upstream::Proxy {
                scheme, host, port, ..
            } => {
                let scheme = match scheme {
                    Scheme::Http => "http",
                    Scheme::Socks5 => "socks5",
                };
                write!(f, "{scheme}://{host}:{port}")
            }
        }
    }
}

fn invalid() -> AppError {
    AppError::new(
        Code::InvalidInput,
        "The proxy must look like http://host:port or socks5://user:password@host:port",
    )
}

fn decode(part: &str) -> String {
    percent_encoding::percent_decode_str(part)
        .decode_utf8_lossy()
        .into_owned()
}

pub fn parse(value: &str) -> Result<Upstream> {
    let value = value.trim();
    if value == DIRECT {
        return Ok(Upstream::Direct);
    }
    let url = Url::parse(value).map_err(|_| invalid())?;
    let scheme = match url.scheme() {
        "http" => Scheme::Http,
        "socks5" => Scheme::Socks5,
        _ => return Err(invalid()),
    };
    let host = url.host_str().ok_or_else(invalid)?;
    let host = host
        .trim_start_matches('[')
        .trim_end_matches(']')
        .to_string();
    let port = url
        .port()
        .or((scheme == Scheme::Http).then_some(80))
        .ok_or_else(invalid)?;
    let auth = (!url.username().is_empty()).then(|| {
        (
            decode(url.username()),
            decode(url.password().unwrap_or_default()),
        )
    });
    Ok(Upstream::Proxy {
        scheme,
        host,
        port,
        auth,
    })
}

/// Reads up to the blank line that ends an HTTP head, one byte at a time so nothing
/// after it is consumed.
async fn read_head(stream: &mut TcpStream) -> std::io::Result<String> {
    let mut head = Vec::new();
    while !head.ends_with(b"\r\n\r\n") {
        if head.len() > 16 * 1024 {
            return Err(std::io::Error::other("header too long"));
        }
        head.push(stream.read_u8().await?);
    }
    Ok(String::from_utf8_lossy(&head).into_owned())
}

/// A tunnel to `host:port` through the upstream.
async fn dial(upstream: &Upstream, host: &str, port: u16) -> std::io::Result<TcpStream> {
    let error = |e: tokio_socks::Error| std::io::Error::other(e.to_string());
    match upstream {
        Upstream::Direct => TcpStream::connect((host, port)).await,
        Upstream::Proxy {
            scheme: Scheme::Socks5,
            host: proxy,
            port: proxy_port,
            auth,
        } => {
            let proxy = (proxy.as_str(), *proxy_port);
            let stream = match auth {
                Some((user, password)) => {
                    Socks5Stream::connect_with_password(proxy, (host, port), user, password).await
                }
                None => Socks5Stream::connect(proxy, (host, port)).await,
            };
            Ok(stream.map_err(error)?.into_inner())
        }
        Upstream::Proxy {
            scheme: Scheme::Http,
            host: proxy,
            port: proxy_port,
            auth,
        } => {
            let mut stream = TcpStream::connect((proxy.as_str(), *proxy_port)).await?;
            let target = if host.contains(':') {
                format!("[{host}]:{port}")
            } else {
                format!("{host}:{port}")
            };
            let mut request = format!("CONNECT {target} HTTP/1.1\r\nHost: {target}\r\n");
            if let Some((user, password)) = auth {
                let token =
                    base64::engine::general_purpose::STANDARD.encode(format!("{user}:{password}"));
                request.push_str(&format!("Proxy-Authorization: Basic {token}\r\n"));
            }
            request.push_str("\r\n");
            stream.write_all(request.as_bytes()).await?;
            let head = read_head(&mut stream).await?;
            match head.split_whitespace().nth(1) {
                Some("200") => Ok(stream),
                Some("407") => Err(std::io::Error::other(
                    "The proxy refused the user name or password (407)",
                )),
                status => Err(std::io::Error::other(format!(
                    "The proxy answered {}",
                    status.unwrap_or("nothing")
                ))),
            }
        }
    }
}

/// `host`, `port` of a `CONNECT` request line.
fn target(head: &str) -> Option<(String, u16)> {
    let mut words = head.split_whitespace();
    if words.next()? != "CONNECT" {
        return None;
    }
    let (host, port) = words.next()?.rsplit_once(':')?;
    let host = host.trim_start_matches('[').trim_end_matches(']');
    Some((host.to_string(), port.parse().ok()?))
}

/// The upstream in use. It can be swapped while connections are being made.
#[derive(Clone)]
pub struct Relay(Arc<RwLock<Upstream>>);

impl Relay {
    pub fn new(upstream: Upstream) -> Self {
        Self(Arc::new(RwLock::new(upstream)))
    }

    pub fn set(&self, upstream: Upstream) {
        *self.0.write().unwrap_or_else(|e| e.into_inner()) = upstream;
    }

    fn upstream(&self) -> Upstream {
        self.0.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    async fn handle(&self, mut client: TcpStream) -> std::io::Result<()> {
        let head = read_head(&mut client).await?;
        // Every address Kumo reaches is HTTPS, so only tunnels are served.
        let Some((host, port)) = target(&head) else {
            return client
                .write_all(b"HTTP/1.1 501 Not Implemented\r\nContent-Length: 0\r\n\r\n")
                .await;
        };
        let upstream = self.upstream();
        let server = tokio::time::timeout(TIMEOUT, dial(&upstream, &host, port))
            .await
            .unwrap_or_else(|_| Err(std::io::ErrorKind::TimedOut.into()));
        match server {
            Ok(mut server) => {
                client
                    .write_all(b"HTTP/1.1 200 Connection established\r\n\r\n")
                    .await?;
                tokio::io::copy_bidirectional(&mut client, &mut server).await?;
                Ok(())
            }
            Err(e) => {
                tracing::warn!("proxy {upstream:?}: {host}:{port}: {e}");
                client
                    .write_all(b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\n\r\n")
                    .await
            }
        }
    }

    pub async fn serve(self, listener: TcpListener) {
        loop {
            match listener.accept().await {
                Ok((client, _)) => {
                    let relay = self.clone();
                    tokio::spawn(async move {
                        let _ = relay.handle(client).await;
                    });
                }
                Err(e) => {
                    tracing::warn!("proxy relay: {e}");
                    tokio::time::sleep(Duration::from_secs(1)).await;
                }
            }
        }
    }
}

/// Reaches `host:port` through the proxy, to tell the user whether it works.
pub async fn test(value: &str, host: &str, port: u16) -> Result<()> {
    let upstream = parse(value)?;
    let fail = |message: String| AppError::new(Code::Network, message);
    tokio::time::timeout(TIMEOUT, dial(&upstream, host, port))
        .await
        .map_err(|_| fail("The proxy did not answer in time".into()))?
        .map_err(|e| fail(e.to_string()))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn listen() -> (TcpListener, u16) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        (listener, port)
    }

    /// Sends back whatever it gets.
    async fn echo() -> u16 {
        let (listener, port) = listen().await;
        tokio::spawn(async move {
            loop {
                let (mut s, _) = listener.accept().await.unwrap();
                tokio::spawn(async move {
                    let (mut read, mut write) = s.split();
                    let _ = tokio::io::copy(&mut read, &mut write).await;
                });
            }
        });
        port
    }

    /// An HTTP proxy that asks for user `me`, password `p@ss`.
    async fn http_proxy() -> u16 {
        let (listener, port) = listen().await;
        tokio::spawn(async move {
            loop {
                let (mut client, _) = listener.accept().await.unwrap();
                tokio::spawn(async move {
                    let head = read_head(&mut client).await.unwrap();
                    let wanted = base64::engine::general_purpose::STANDARD.encode("me:p@ss");
                    if !head.contains(&format!("Basic {wanted}")) {
                        let _ = client.write_all(b"HTTP/1.1 407 Auth\r\n\r\n").await;
                        return;
                    }
                    let (host, port) = target(&head).unwrap();
                    let mut server = TcpStream::connect((host, port)).await.unwrap();
                    client.write_all(b"HTTP/1.1 200 OK\r\n\r\n").await.unwrap();
                    let _ = tokio::io::copy_bidirectional(&mut client, &mut server).await;
                });
            }
        });
        port
    }

    #[test]
    fn parses_proxy_addresses_and_hides_the_password() {
        let upstream = parse("socks5://me:p%40ss@[::1]:1080").unwrap();
        assert!(matches!(
            &upstream,
            Upstream::Proxy { host, port: 1080, auth: Some((user, password)), .. }
                if host == "::1" && user == "me" && password == "p@ss"
        ));
        assert!(!format!("{upstream:?}").contains("ss@"));
        assert_eq!(parse("direct").unwrap(), Upstream::Direct);
        for bad in ["", "host:8080", "https://h:1", "socks5://h", "ftp://h:21"] {
            assert!(parse(bad).is_err(), "{bad}");
        }
    }

    #[tokio::test]
    async fn the_relay_tunnels_through_an_http_proxy_with_a_password() {
        let target_port = echo().await;
        let proxy = http_proxy().await;
        let relay = Relay::new(parse(&format!("http://me:p%40ss@127.0.0.1:{proxy}")).unwrap());
        let (listener, port) = listen().await;
        tokio::spawn(relay.clone().serve(listener));

        let tunnel = Upstream::Proxy {
            scheme: Scheme::Http,
            host: "127.0.0.1".into(),
            port,
            auth: None,
        };
        let mut stream = dial(&tunnel, "127.0.0.1", target_port).await.unwrap();
        stream.write_all(b"hello").await.unwrap();
        let mut back = [0; 5];
        stream.read_exact(&mut back).await.unwrap();
        assert_eq!(&back, b"hello");

        // A new upstream applies to the next connection.
        relay.set(parse(&format!("http://me:wrong@127.0.0.1:{proxy}")).unwrap());
        assert!(dial(&tunnel, "127.0.0.1", target_port).await.is_err());
        let refused = test(
            &format!("http://127.0.0.1:{proxy}"),
            "127.0.0.1",
            target_port,
        )
        .await
        .unwrap_err();
        assert!(refused.message.contains("407"));
    }

    #[tokio::test]
    async fn dials_through_socks5() {
        let target_port = echo().await;
        let (listener, port) = listen().await;
        tokio::spawn(async move {
            let (mut client, _) = listener.accept().await.unwrap();
            let mut hello = [0; 3];
            client.read_exact(&mut hello).await.unwrap();
            client.write_all(&[5, 0]).await.unwrap();
            let mut request = [0; 10];
            client.read_exact(&mut request).await.unwrap();
            let port = u16::from_be_bytes([request[8], request[9]]);
            let mut server = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
            client
                .write_all(&[5, 0, 0, 1, 0, 0, 0, 0, 0, 0])
                .await
                .unwrap();
            let _ = tokio::io::copy_bidirectional(&mut client, &mut server).await;
        });
        let upstream = parse(&format!("socks5://127.0.0.1:{port}")).unwrap();
        let mut stream = dial(&upstream, "127.0.0.1", target_port).await.unwrap();
        stream.write_all(b"ok").await.unwrap();
        let mut back = [0; 2];
        stream.read_exact(&mut back).await.unwrap();
        assert_eq!(&back, b"ok");
    }
}
