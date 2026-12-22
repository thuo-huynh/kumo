//! Google Cast (Chromecast, Nest, Android TV): CASTV2, length-prefixed protobuf over TLS,
//! playing through Google's Default Media Receiver.

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use serde_json::{json, Value};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::time::{timeout_at, Instant};
use tokio_rustls::rustls;
use tokio_rustls::TlsConnector;

use super::{Media, Renderer, State, Status};
use crate::error::{AppError, Code, Result};

/// The Default Media Receiver.
const APP: &str = "CC1AD845";
const SENDER: &str = "sender-0";
const RECEIVER: &str = "receiver-0";
const CONNECTION: &str = "urn:x-cast:com.google.cast.tp.connection";
const HEARTBEAT: &str = "urn:x-cast:com.google.cast.tp.heartbeat";
const RECEIVER_NS: &str = "urn:x-cast:com.google.cast.receiver";
const MEDIA_NS: &str = "urn:x-cast:com.google.cast.media";
const REPLY: Duration = Duration::from_secs(5);
/// Starting the receiver app on a sleeping TV, or a load over a slow line, takes a while.
const SLOW: Duration = Duration::from_secs(20);
const MAX_FRAME: usize = 64 * 1024;

#[derive(Debug, Clone, PartialEq)]
pub struct CastMessage {
    pub source: String,
    pub destination: String,
    pub namespace: String,
    pub payload: String,
}

fn varint(out: &mut Vec<u8>, mut value: u64) {
    while value >= 0x80 {
        out.push(value as u8 | 0x80);
        value >>= 7;
    }
    out.push(value as u8);
}

fn read_varint(bytes: &[u8], at: &mut usize) -> Option<u64> {
    let mut value = 0;
    for shift in (0..64).step_by(7) {
        let byte = *bytes.get(*at)?;
        *at += 1;
        value |= u64::from(byte & 0x7f) << shift;
        if byte < 0x80 {
            return Some(value);
        }
    }
    None
}

impl CastMessage {
    /// The `CastMessage` of cast_channel.proto, with its length in front.
    pub fn encode(&self) -> Vec<u8> {
        let mut body = vec![0x08, 0x00];
        let mut text = |tag: u8, value: &str| {
            body.push(tag);
            varint(&mut body, value.len() as u64);
            body.extend_from_slice(value.as_bytes());
        };
        text(0x12, &self.source);
        text(0x1a, &self.destination);
        text(0x22, &self.namespace);
        body.extend_from_slice(&[0x28, 0x00]);
        body.push(0x32);
        varint(&mut body, self.payload.len() as u64);
        body.extend_from_slice(self.payload.as_bytes());
        let mut frame = (body.len() as u32).to_be_bytes().to_vec();
        frame.extend(body);
        frame
    }

    /// From the bytes after the length.
    pub fn decode(bytes: &[u8]) -> Option<Self> {
        let mut at = 0;
        let mut message = CastMessage {
            source: String::new(),
            destination: String::new(),
            namespace: String::new(),
            payload: String::new(),
        };
        while at < bytes.len() {
            let tag = read_varint(bytes, &mut at)?;
            match tag & 7 {
                0 => {
                    read_varint(bytes, &mut at)?;
                }
                2 => {
                    let length = usize::try_from(read_varint(bytes, &mut at)?).ok()?;
                    let end = at.checked_add(length)?;
                    let field = bytes.get(at..end)?;
                    at = end;
                    let slot = match tag >> 3 {
                        2 => &mut message.source,
                        3 => &mut message.destination,
                        4 => &mut message.namespace,
                        6 => &mut message.payload,
                        _ => continue,
                    };
                    *slot = String::from_utf8(field.to_vec()).ok()?;
                }
                _ => return None,
            }
        }
        Some(message)
    }
}

fn gone(message: impl Into<String>) -> AppError {
    AppError::new(Code::Network, message)
}

fn refused(message: impl Into<String>) -> AppError {
    AppError::new(Code::Stream, message)
}

pub struct Chromecast<S> {
    stream: S,
    /// Bytes read that do not make a whole frame yet, so a timeout loses nothing.
    buffer: Vec<u8>,
    request: u64,
    /// The receiver app's address, and its session for stopping it.
    transport: String,
    session: String,
    media_session: Option<i64>,
    status: Status,
    volume: f64,
}

impl<S: AsyncRead + AsyncWrite + Unpin + Send> Chromecast<S> {
    /// Connects to the receiver and starts the Default Media Receiver.
    pub async fn open(stream: S) -> Result<Self> {
        let mut cast = Self {
            stream,
            buffer: Vec::new(),
            request: 0,
            transport: String::new(),
            session: String::new(),
            media_session: None,
            status: Status::default(),
            volume: 1.0,
        };
        cast.send(RECEIVER, CONNECTION, json!({"type": "CONNECT"}))
            .await?;
        cast.request(RECEIVER, RECEIVER_NS, json!({"type": "GET_STATUS"}))
            .await?;
        let id = cast.next_request();
        cast.send(
            RECEIVER,
            RECEIVER_NS,
            json!({"type": "LAUNCH", "appId": APP, "requestId": id}),
        )
        .await?;
        let until = Instant::now() + SLOW;
        while cast.transport.is_empty() {
            let (_, payload) = cast.receive(until).await?;
            if payload["type"] == "LAUNCH_ERROR" {
                return Err(refused("The device could not start the player"));
            }
        }
        let transport = cast.transport.clone();
        cast.send(&transport, CONNECTION, json!({"type": "CONNECT"}))
            .await?;
        Ok(cast)
    }

    fn next_request(&mut self) -> u64 {
        self.request += 1;
        self.request
    }

    async fn send(&mut self, destination: &str, namespace: &str, payload: Value) -> Result<()> {
        let frame = CastMessage {
            source: SENDER.into(),
            destination: destination.into(),
            namespace: namespace.into(),
            payload: payload.to_string(),
        }
        .encode();
        let write = async {
            self.stream.write_all(&frame).await?;
            self.stream.flush().await
        };
        tokio::time::timeout(REPLY, write)
            .await
            .map_err(|_| gone("The device stopped reading"))?
            .map_err(|e| gone(e.to_string()))
    }

    async fn frame(&mut self) -> Result<CastMessage> {
        loop {
            if let Some(length) = self.buffer.first_chunk::<4>() {
                let length = u32::from_be_bytes(*length) as usize;
                if length > MAX_FRAME {
                    return Err(gone("The device sent too much"));
                }
                if self.buffer.len() >= 4 + length {
                    let message = CastMessage::decode(&self.buffer[4..4 + length]);
                    self.buffer.drain(..4 + length);
                    return message.ok_or_else(|| gone("The device sent nonsense"));
                }
            }
            let read = self
                .stream
                .read_buf(&mut self.buffer)
                .await
                .map_err(|e| gone(e.to_string()))?;
            if read == 0 {
                return Err(gone("The device closed the connection"));
            }
        }
    }

    /// The next message, after answering pings and taking in any status it carries.
    async fn receive(&mut self, until: Instant) -> Result<(CastMessage, Value)> {
        loop {
            let message = timeout_at(until, self.frame())
                .await
                .map_err(|_| gone("The device did not answer"))??;
            let payload: Value = serde_json::from_str(&message.payload).unwrap_or_default();
            match (message.namespace.as_str(), payload["type"].as_str()) {
                (HEARTBEAT, Some("PING")) => {
                    let source = message.source.clone();
                    self.send(&source, HEARTBEAT, json!({"type": "PONG"}))
                        .await?;
                    continue;
                }
                (CONNECTION, Some("CLOSE")) if message.source == self.transport => {
                    self.status.state = State::Gone;
                }
                (RECEIVER_NS, Some("RECEIVER_STATUS")) => self.receiver_status(&payload),
                (MEDIA_NS, Some("MEDIA_STATUS")) => self.media_status(&payload),
                _ => {}
            }
            return Ok((message, payload));
        }
    }

    async fn request(
        &mut self,
        destination: &str,
        namespace: &str,
        payload: Value,
    ) -> Result<Value> {
        self.request_within(REPLY, destination, namespace, payload)
            .await
    }

    async fn request_within(
        &mut self,
        time: Duration,
        destination: &str,
        namespace: &str,
        mut payload: Value,
    ) -> Result<Value> {
        let id = self.next_request();
        payload["requestId"] = json!(id);
        self.send(destination, namespace, payload).await?;
        self.reply(id, Instant::now() + time).await
    }

    async fn reply(&mut self, id: u64, until: Instant) -> Result<Value> {
        loop {
            let (_, payload) = self.receive(until).await?;
            if payload["requestId"].as_u64() == Some(id) {
                return Ok(payload);
            }
        }
    }

    fn receiver_status(&mut self, payload: &Value) {
        let status = &payload["status"];
        if let Some(level) = status["volume"]["level"].as_f64() {
            self.volume = level;
        }
        let app = status["applications"]
            .as_array()
            .and_then(|apps| apps.iter().find(|app| app["appId"] == APP));
        let transport = app.and_then(|app| app["transportId"].as_str());
        if self.transport.is_empty() {
            if let Some(transport) = transport {
                self.transport = transport.to_string();
                self.session = app
                    .and_then(|app| app["sessionId"].as_str())
                    .unwrap_or_default()
                    .to_string();
            }
        } else if transport != Some(self.transport.as_str()) {
            // Another app has the screen, or ours was stopped there.
            self.status.state = State::Gone;
        }
    }

    fn media_status(&mut self, payload: &Value) {
        let Some(media) = payload["status"].as_array().and_then(|s| s.first()) else {
            return;
        };
        // Statuses of the load before this one must not end this one.
        if self.media_session.is_none() || media["mediaSessionId"].as_i64() != self.media_session {
            return;
        }
        if self.status.state == State::Gone {
            return;
        }
        let state = match (media["playerState"].as_str(), media["idleReason"].as_str()) {
            (Some("PLAYING"), _) => State::Playing,
            (Some("PAUSED"), _) => State::Paused,
            (Some("IDLE"), Some("FINISHED")) => State::Finished,
            (Some("IDLE"), Some("ERROR")) => State::Failed,
            // Stopped or replaced by someone else.
            (Some("IDLE"), Some("CANCELLED" | "INTERRUPTED")) => State::Gone,
            _ => State::Buffering,
        };
        self.status.state = state;
        // An idle status says zero; the last position heard is the one to keep.
        if !matches!(media["playerState"].as_str(), Some("IDLE")) {
            if let Some(position) = media["currentTime"].as_f64() {
                self.status.position = position;
            }
        }
        if let Some(duration) = media["media"]["duration"].as_f64() {
            self.status.duration = duration;
        }
    }

    async fn control(&mut self, mut payload: Value) -> Result<()> {
        let Some(media_session) = self.media_session else {
            return Ok(());
        };
        payload["mediaSessionId"] = json!(media_session);
        let transport = self.transport.clone();
        let reply = self.request(&transport, MEDIA_NS, payload).await?;
        match reply["type"].as_str() {
            Some("MEDIA_STATUS") => Ok(()),
            other => Err(refused(format!(
                "The device answered {}",
                other.unwrap_or("nothing")
            ))),
        }
    }
}

#[async_trait]
impl<S: AsyncRead + AsyncWrite + Unpin + Send> Renderer for Chromecast<S> {
    async fn current_volume(&mut self) -> Result<f64> {
        Ok(self.volume)
    }

    async fn load(&mut self, media: &Media, at: f64, autoplay: bool) -> Result<()> {
        self.media_session = None;
        self.status = Status {
            state: State::Buffering,
            position: at,
            duration: media.track.duration_sec,
        };
        let images: Vec<Value> = media
            .track
            .cover
            .iter()
            .map(|url| json!({ "url": url }))
            .collect();
        let load = json!({
            "type": "LOAD",
            "autoplay": autoplay,
            "currentTime": at,
            "media": {
                "contentId": media.url,
                "contentType": media.content_type,
                "streamType": "BUFFERED",
                "duration": media.track.duration_sec,
                "metadata": {
                    "metadataType": 3,
                    "title": media.track.title,
                    "artist": media.track.artists.join(", "),
                    "images": images,
                },
            },
        });
        let transport = self.transport.clone();
        let reply = self
            .request_within(SLOW, &transport, MEDIA_NS, load)
            .await?;
        if reply["type"] != "MEDIA_STATUS" {
            return Err(refused("The device could not load the audio"));
        }
        self.media_session = reply["status"][0]["mediaSessionId"].as_i64();
        if self.media_session.is_none() {
            return Err(refused("The device could not load the audio"));
        }
        self.media_status(&reply);
        Ok(())
    }

    async fn play(&mut self) -> Result<()> {
        self.control(json!({"type": "PLAY"})).await
    }

    async fn pause(&mut self) -> Result<()> {
        self.control(json!({"type": "PAUSE"})).await
    }

    async fn seek(&mut self, position: f64) -> Result<()> {
        self.status.position = position;
        self.control(json!({"type": "SEEK", "currentTime": position}))
            .await
    }

    async fn set_volume(&mut self, volume: f64, muted: bool) -> Result<()> {
        for volume in [json!({ "level": volume }), json!({ "muted": muted })] {
            self.request(
                RECEIVER,
                RECEIVER_NS,
                json!({"type": "SET_VOLUME", "volume": volume}),
            )
            .await?;
        }
        Ok(())
    }

    async fn poll(&mut self) -> Result<Status> {
        self.send(RECEIVER, HEARTBEAT, json!({"type": "PING"}))
            .await?;
        self.request(RECEIVER, RECEIVER_NS, json!({"type": "GET_STATUS"}))
            .await?;
        if self.media_session.is_some() && self.status.state != State::Gone {
            let transport = self.transport.clone();
            self.request(&transport, MEDIA_NS, json!({"type": "GET_STATUS"}))
                .await?;
        }
        Ok(self.status)
    }

    async fn close(&mut self) {
        // Not ours to stop once someone else has it.
        if self.status.state == State::Gone {
            return;
        }
        let id = self.next_request();
        let stop = json!({"type": "STOP", "sessionId": self.session, "requestId": id});
        let _ = self.send(RECEIVER, RECEIVER_NS, stop).await;
    }
}

/// Cast devices present a certificate from Google's device CA, for no host name, so the
/// usual chain check cannot apply. The handshake signature is still verified. What this
/// connection carries is playback control and the proxy's address; see ADR 0017.
#[derive(Debug)]
struct DeviceCertificate(Arc<rustls::crypto::CryptoProvider>);

impl rustls::client::danger::ServerCertVerifier for DeviceCertificate {
    fn verify_server_cert(
        &self,
        _end_entity: &rustls::pki_types::CertificateDer<'_>,
        _intermediates: &[rustls::pki_types::CertificateDer<'_>],
        _server_name: &rustls::pki_types::ServerName<'_>,
        _ocsp_response: &[u8],
        _now: rustls::pki_types::UnixTime,
    ) -> std::result::Result<rustls::client::danger::ServerCertVerified, rustls::Error> {
        Ok(rustls::client::danger::ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &rustls::pki_types::CertificateDer<'_>,
        dss: &rustls::DigitallySignedStruct,
    ) -> std::result::Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls12_signature(
            message,
            cert,
            dss,
            &self.0.signature_verification_algorithms,
        )
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &rustls::pki_types::CertificateDer<'_>,
        dss: &rustls::DigitallySignedStruct,
    ) -> std::result::Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(
            message,
            cert,
            dss,
            &self.0.signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<rustls::SignatureScheme> {
        self.0.signature_verification_algorithms.supported_schemes()
    }
}

/// A TLS connection to a device on the local network, and nowhere else.
pub async fn connect(
    address: SocketAddr,
) -> Result<Chromecast<tokio_rustls::client::TlsStream<TcpStream>>> {
    if !crate::remote::is_lan(address.ip()) {
        return Err(gone("Not a device on this network"));
    }
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let config = rustls::ClientConfig::builder_with_provider(provider.clone())
        .with_safe_default_protocol_versions()
        .map_err(|e| gone(e.to_string()))?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(DeviceCertificate(provider)))
        .with_no_client_auth();
    let open = async {
        let tcp = TcpStream::connect(address).await?;
        TlsConnector::from(Arc::new(config))
            .connect(rustls::pki_types::ServerName::from(address.ip()), tcp)
            .await
    };
    let stream = tokio::time::timeout(REPLY, open)
        .await
        .map_err(|_| gone("The device did not answer"))?
        .map_err(|e| gone(e.to_string()))?;
    Chromecast::open(stream).await
}
