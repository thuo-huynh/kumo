//! The one stream a device may fetch. The server lives as long as the cast session,
//! listens on the LAN address only, answers only the device being cast to, and only at a
//! random address that names the current load.

use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, Mutex, MutexGuard};

use async_trait::async_trait;
use axum::body::Body;
use axum::extract::{ConnectInfo, Request, State};
use axum::http::{header, Method, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Router;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use futures_util::StreamExt;
use tokio::net::TcpListener;
use tokio::sync::watch;

use crate::error::{AppError, Code, Result};
use crate::remote::server::{Audio, Upstream};
use crate::remote::{playable, random};
use crate::stream::StreamInfo;

/// Where the bytes of a Track come from; faked in tests.
#[async_trait]
pub trait Source: Send + Sync {
    /// The stream for a device, given the URL the Player loaded. `aac` asks for one that
    /// plain speakers can decode; `fresh` for a new URL after the old one was refused.
    async fn stream(&self, url: &str, aac: bool, fresh: bool) -> Result<StreamInfo>;
}

struct Entry {
    /// `<random>.<extension>`, the last part of the address.
    name: String,
    original: String,
    url: String,
    content_type: String,
    /// Dropped with the entry, which ends any response still being sent.
    live: watch::Sender<()>,
}

struct Context {
    device: IpAddr,
    aac: bool,
    upstream: Arc<dyn Upstream>,
    source: Arc<dyn Source>,
    entry: Mutex<Option<Entry>>,
}

impl Context {
    fn lock(&self) -> MutexGuard<'_, Option<Entry>> {
        self.entry.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// Dropping it closes the server and every response.
pub struct Proxy {
    address: SocketAddr,
    context: Arc<Context>,
    task: tokio::task::JoinHandle<()>,
}

impl Drop for Proxy {
    fn drop(&mut self) {
        self.clear();
        self.task.abort();
    }
}

fn extension(content_type: &str) -> &'static str {
    if content_type.contains("webm") {
        "webm"
    } else {
        "m4a"
    }
}

impl Proxy {
    pub async fn start(
        bind: SocketAddr,
        device: IpAddr,
        aac: bool,
        upstream: Arc<dyn Upstream>,
        source: Arc<dyn Source>,
    ) -> Result<Self> {
        // Never every interface.
        if bind.ip().is_unspecified() || !crate::remote::is_lan(bind.ip()) {
            return Err(AppError::new(Code::Network, "Not a local network address"));
        }
        let listener = TcpListener::bind(bind).await?;
        let address = listener.local_addr()?;
        let context = Arc::new(Context {
            device: device.to_canonical(),
            aac,
            upstream,
            source,
            entry: Mutex::new(None),
        });
        let router = Router::new().fallback(serve).with_state(context.clone());
        let task = tokio::spawn(async move {
            let service = router.into_make_service_with_connect_info::<SocketAddr>();
            if let Err(e) = axum::serve(listener, service).await {
                tracing::error!("cast proxy: {e}");
            }
        });
        Ok(Self {
            address,
            context,
            task,
        })
    }

    /// Makes `url`'s Track the one served, under a new address. The one before is gone.
    pub async fn publish(&self, url: &str) -> Result<(String, String)> {
        self.clear();
        let stream = self
            .context
            .source
            .stream(url, self.context.aac, false)
            .await?;
        if !playable(&stream.url) {
            return Err(AppError::new(Code::InvalidInput, "Not an audio stream"));
        }
        // "audio/webm; codecs=..." is more than some renderers accept.
        let content_type = stream
            .mime_type
            .split(';')
            .next()
            .unwrap_or_default()
            .trim()
            .to_string();
        let name = format!(
            "{}.{}",
            URL_SAFE_NO_PAD.encode(random::<16>()?),
            extension(&content_type)
        );
        let address = format!("http://{}/cast/{name}", self.address);
        *self.context.lock() = Some(Entry {
            name,
            original: url.to_string(),
            url: stream.url,
            content_type: content_type.clone(),
            live: watch::channel(()).0,
        });
        Ok((address, content_type))
    }

    pub fn clear(&self) {
        self.context.lock().take();
    }
}

/// `bytes 0-1/1234` -> `1234`.
fn total(content_range: Option<&str>) -> Option<String> {
    let total = content_range?.rsplit_once('/')?.1;
    total.parse::<u64>().ok().map(|n| n.to_string())
}

async fn serve(
    State(context): State<Arc<Context>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    request: Request,
) -> Response {
    if peer.ip().to_canonical() != context.device {
        return StatusCode::FORBIDDEN.into_response();
    }
    let head = request.method() == Method::HEAD;
    if !head && request.method() != Method::GET {
        return StatusCode::METHOD_NOT_ALLOWED.into_response();
    }
    let wanted = request.uri().path().strip_prefix("/cast/");
    let found = context
        .lock()
        .as_ref()
        .filter(|e| Some(e.name.as_str()) == wanted)
        .map(|e| {
            (
                e.name.clone(),
                e.original.clone(),
                e.url.clone(),
                e.content_type.clone(),
                e.live.subscribe(),
            )
        });
    let Some((name, original, url, content_type, mut live)) = found else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let range = request
        .headers()
        .get(header::RANGE)
        .and_then(|v| v.to_str().ok());
    let asked = if head { Some("bytes=0-1") } else { range };
    let audio = match fetch(&context, &name, &original, &url, asked).await {
        Ok(audio) => audio,
        Err(e) => {
            tracing::warn!("cast stream: {e}");
            return StatusCode::BAD_GATEWAY.into_response();
        }
    };
    let mut status = StatusCode::from_u16(audio.status).unwrap_or(StatusCode::BAD_GATEWAY);
    let mut length = audio.content_length;
    let mut content_range = audio.content_range;
    // A range was only sent upstream because YouTube wants one.
    if status == StatusCode::PARTIAL_CONTENT && (head || range.is_none()) {
        if head {
            length = total(content_range.as_deref());
        }
        status = StatusCode::OK;
        content_range = None;
    }
    let mut response = Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, content_type)
        .header(header::ACCEPT_RANGES, "bytes")
        // Some DLNA renderers will not play without these.
        .header("transferMode.dlna.org", "Streaming")
        .header(
            "contentFeatures.dlna.org",
            "DLNA.ORG_OP=01;DLNA.ORG_CI=0;DLNA.ORG_FLAGS=01700000000000000000000000000000",
        );
    for (header, value) in [
        (header::CONTENT_LENGTH, length),
        (header::CONTENT_RANGE, content_range),
    ] {
        if let Some(value) = value {
            response = response.header(header, value);
        }
    }
    let body = if head {
        Body::empty()
    } else {
        // Ends as soon as this stops being the current load, or casting stops.
        let ended = Box::pin(async move { while live.changed().await.is_ok() {} });
        Body::from_stream(audio.body.take_until(ended))
    };
    response
        .body(body)
        .unwrap_or_else(|_| StatusCode::BAD_GATEWAY.into_response())
}

/// Asks upstream, once more with a new URL when the old one expired.
async fn fetch(
    context: &Context,
    name: &str,
    original: &str,
    url: &str,
    range: Option<&str>,
) -> Result<Audio> {
    let audio = context.upstream.get(url, range).await?;
    if audio.status != 403 && audio.status != 410 {
        return Ok(audio);
    }
    let stream = context.source.stream(original, context.aac, true).await?;
    if !playable(&stream.url) {
        return Err(AppError::new(Code::InvalidInput, "Not an audio stream"));
    }
    if let Some(entry) = context.lock().as_mut().filter(|e| e.name == name) {
        entry.url = stream.url.clone();
    }
    context.upstream.get(&stream.url, range).await
}
