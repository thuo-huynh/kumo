//! HTTP and WebSocket for paired phones. Every request passes `guard` first: from the
//! local network, addressed to this server by IP, and carrying a device token. Pairing is
//! the one request without a token; it carries the one-time code instead.

use std::net::SocketAddr;
use std::sync::Arc;

use async_trait::async_trait;
use axum::body::{Body, Bytes};
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{ConnectInfo, Path, Request, State};
use axum::http::{header, HeaderMap, HeaderValue, Method, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Extension, Router};
use futures_util::stream::BoxStream;
use futures_util::StreamExt;
use tokio::net::TcpListener;
use tokio::sync::watch;

use super::{is_lan, playable, FromPhone, Hub};
use crate::error::{AppError, Code, Result};

const COOKIE: &str = "kumo_remote";
/// The largest thing a phone has to say is one command.
const MAX_MESSAGE: usize = 4 * 1024;
/// The page may only talk to Kumo; covers come straight from YouTube's image hosts.
const CSP: &str = "default-src 'self'; img-src 'self' data: https://*.googleusercontent.com \
https://*.ggpht.com https://*.ytimg.com; style-src 'self' 'unsafe-inline'; \
base-uri 'none'; form-action 'none'; frame-ancestors 'none'";

/// The built phone page; faked in tests.
pub trait Assets: Send + Sync {
    /// Bytes and content type of a file of the frontend build.
    fn get(&self, path: &str) -> Option<(Vec<u8>, String)>;
}

pub struct Audio {
    pub status: u16,
    pub content_type: Option<String>,
    pub content_length: Option<String>,
    pub content_range: Option<String>,
    pub body: BoxStream<'static, std::io::Result<Bytes>>,
}

/// The media server; faked in tests.
#[async_trait]
pub trait Upstream: Send + Sync {
    async fn get(&self, url: &str, range: Option<&str>) -> Result<Audio>;
    /// Another URL for the audio an expired one served.
    async fn refresh(&self, _url: &str) -> Result<String> {
        Err(AppError::new(Code::Stream, "The stream URL expired"))
    }
}

struct Context {
    hub: Arc<Hub>,
    assets: Arc<dyn Assets>,
    upstream: Arc<dyn Upstream>,
    /// `ip:port`, the only `Host` accepted: a web page that rebinds its DNS name to this
    /// address still sends its own name.
    host: String,
    stopped: watch::Receiver<bool>,
}

#[derive(Clone)]
struct DeviceId(String);

/// A running server; dropping it closes it and every connection.
pub struct Server {
    pub address: SocketAddr,
    stop: watch::Sender<bool>,
    hub: Arc<Hub>,
    task: tokio::task::JoinHandle<()>,
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.stop.send(true);
        self.hub.disconnect_all();
        self.task.abort();
    }
}

pub async fn start(
    hub: Arc<Hub>,
    assets: Arc<dyn Assets>,
    upstream: Arc<dyn Upstream>,
    bind: SocketAddr,
) -> Result<Server> {
    let listener = TcpListener::bind(bind).await?;
    let address = listener.local_addr()?;
    let (stop, stopped) = watch::channel(false);
    let context = Arc::new(Context {
        hub: hub.clone(),
        assets,
        upstream,
        host: address.to_string(),
        stopped,
    });
    let router = Router::new()
        .route("/", get(page))
        .route("/assets/{*path}", get(asset))
        .route("/ws", get(socket))
        .route("/stream/{load}", get(stream))
        .route("/pair", get(pair))
        // Also over unknown paths, so nothing answers without passing the guard.
        .fallback(|| async { StatusCode::NOT_FOUND })
        .layer(middleware::from_fn_with_state(context.clone(), guard))
        .with_state(context);
    let task = tokio::spawn(async move {
        let service = router.into_make_service_with_connect_info::<SocketAddr>();
        if let Err(e) = axum::serve(listener, service).await {
            tracing::error!("phone remote: {e}");
        }
    });
    Ok(Server {
        address,
        stop,
        hub,
        task,
    })
}

fn text(headers: &HeaderMap, name: header::HeaderName) -> Option<&str> {
    headers.get(name).and_then(|v| v.to_str().ok())
}

fn token(headers: &HeaderMap) -> Option<&str> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .find_map(|(name, value)| (name == COOKIE).then_some(value))
}

async fn guard(
    State(context): State<Arc<Context>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    mut request: Request,
    next: Next,
) -> Response {
    // A kept-alive connection outlives the listener, so "off" is checked here too.
    if *context.stopped.borrow() || !is_lan(peer.ip()) {
        return StatusCode::FORBIDDEN.into_response();
    }
    if text(request.headers(), header::HOST) != Some(context.host.as_str()) {
        return StatusCode::FORBIDDEN.into_response();
    }
    if request.method() != Method::GET {
        return StatusCode::METHOD_NOT_ALLOWED.into_response();
    }
    if request.uri().path() != "/pair" {
        match token(request.headers()).and_then(|t| context.hub.device_of(t)) {
            Some(device) => {
                request.extensions_mut().insert(DeviceId(device));
            }
            None => return StatusCode::UNAUTHORIZED.into_response(),
        }
    }
    let mut response = next.run(request).await;
    let headers = response.headers_mut();
    for (name, value) in [
        (header::CACHE_CONTROL, "no-store"),
        (header::REFERRER_POLICY, "no-referrer"),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        (header::CONTENT_SECURITY_POLICY, CSP),
    ] {
        headers.insert(name, HeaderValue::from_static(value));
    }
    response
}

async fn pair(State(context): State<Arc<Context>>, request: Request) -> Response {
    let code = request
        .uri()
        .query()
        .and_then(|q| q.strip_prefix("code="))
        .unwrap_or_default();
    let agent = text(request.headers(), header::USER_AGENT).unwrap_or_default();
    match context.hub.pair(code, agent) {
        Ok(Some(token)) => (
            StatusCode::SEE_OTHER,
            [
                (header::LOCATION, "/".to_string()),
                (
                    header::SET_COOKIE,
                    format!("{COOKIE}={token}; Path=/; Max-Age=31536000; HttpOnly; SameSite=Lax"),
                ),
            ],
        )
            .into_response(),
        Ok(None) => (
            StatusCode::UNAUTHORIZED,
            "This code has expired or was used.",
        )
            .into_response(),
        Err(e) => {
            tracing::error!("phone remote pairing: {e}");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

fn file(context: &Context, path: &str) -> Response {
    match context.assets.get(path) {
        Some((bytes, mime)) => ([(header::CONTENT_TYPE, mime)], bytes).into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn page(State(context): State<Arc<Context>>) -> Response {
    file(&context, "remote.html")
}

async fn asset(State(context): State<Arc<Context>>, Path(path): Path<String>) -> Response {
    if path
        .split(['/', '\\'])
        .any(|part| part == ".." || part.is_empty())
    {
        return StatusCode::NOT_FOUND.into_response();
    }
    file(&context, &format!("assets/{path}"))
}

async fn socket(
    State(context): State<Arc<Context>>,
    Extension(DeviceId(device)): Extension<DeviceId>,
    headers: HeaderMap,
    upgrade: WebSocketUpgrade,
) -> Response {
    // Browsers attach cookies to sockets opened by any page, so the page must be ours.
    let origin = format!("http://{}", context.host);
    if text(&headers, header::ORIGIN) != Some(origin.as_str()) {
        return StatusCode::FORBIDDEN.into_response();
    }
    upgrade
        .max_message_size(MAX_MESSAGE)
        .max_frame_size(MAX_MESSAGE)
        .on_upgrade(move |socket| talk(context, device, socket))
}

async fn talk(context: Arc<Context>, device: String, mut socket: WebSocket) {
    let Some((id, mut outgoing)) = context.hub.connect(&device) else {
        return;
    };
    let mut stopped = context.stopped.clone();
    loop {
        tokio::select! {
            message = outgoing.recv() => {
                // The hub drops the sender to close this socket (revoked, turned off).
                let Some(message) = message else { break };
                let Ok(json) = serde_json::to_string(&message) else { continue };
                if socket.send(Message::Text(json.into())).await.is_err() {
                    break;
                }
            }
            incoming = socket.recv() => match incoming {
                Some(Ok(Message::Text(text))) => {
                    if let Ok(message) = serde_json::from_str::<FromPhone>(&text) {
                        context.hub.receive(id, &device, message);
                    }
                }
                Some(Ok(Message::Close(_))) | Some(Err(_)) | None => break,
                Some(Ok(_)) => {}
            },
            _ = stopped.changed() => break,
        }
    }
    context.hub.disconnect(id);
}

/// Asks upstream, once more with a new URL when the old one expired.
async fn fetch(
    context: &Context,
    device: &str,
    load: u64,
    url: &str,
    range: Option<&str>,
) -> Result<Audio> {
    let audio = context.upstream.get(url, range).await?;
    if audio.status != 403 && audio.status != 410 {
        return Ok(audio);
    }
    let fresh = context.upstream.refresh(url).await?;
    if !playable(&fresh) {
        return Err(AppError::new(Code::InvalidInput, "Not an audio stream"));
    }
    context.hub.replace_url(device, load, &fresh);
    context.upstream.get(&fresh, range).await
}

async fn stream(
    State(context): State<Arc<Context>>,
    Extension(DeviceId(device)): Extension<DeviceId>,
    Path(load): Path<u64>,
    headers: HeaderMap,
) -> Response {
    let Some((url, mut live)) = context.hub.stream_for(&device, load) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let range = text(&headers, header::RANGE);
    let audio = match fetch(&context, &device, load, &url, range).await {
        Ok(audio) => audio,
        Err(e) => {
            tracing::warn!("phone remote stream: {e}");
            return StatusCode::BAD_GATEWAY.into_response();
        }
    };
    let status = StatusCode::from_u16(audio.status).unwrap_or(StatusCode::BAD_GATEWAY);
    let mut response = Response::builder()
        .status(status)
        .header(header::ACCEPT_RANGES, "bytes");
    for (name, value) in [
        (header::CONTENT_TYPE, audio.content_type),
        (header::CONTENT_LENGTH, audio.content_length),
        (header::CONTENT_RANGE, audio.content_range),
    ] {
        if let Some(value) = value {
            response = response.header(name, value);
        }
    }
    // Ends as soon as this phone stops being the output.
    let ended = Box::pin(async move { while live.changed().await.is_ok() {} });
    response
        .body(Body::from_stream(audio.body.take_until(ended)))
        .unwrap_or_else(|_| StatusCode::BAD_GATEWAY.into_response())
}

#[cfg(test)]
mod tests;
