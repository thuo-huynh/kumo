//! A real session and proxy on 127.0.0.1, with a fake device at the other end of the
//! protocol and a fake media server.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use axum::body::Bytes;
use futures_util::StreamExt;
use serde_json::{json, Value};
use tokio::io::{AsyncReadExt, AsyncWriteExt, DuplexStream};

use super::chromecast::{CastMessage, Chromecast};
use super::proxy::{Proxy, Source};
use super::session::{CastEvent, Desktop, Session};
use super::{Renderer, TrackMeta};
use crate::error::Result;
use crate::remote::server::{Audio, Upstream};
use crate::remote::{AudioEvent, DeskAudio};
use crate::stream::StreamInfo;

const BYTES: &[u8] = b"0123456789";
const SONG: &str = "https://a.googlevideo.com/videoplayback?mime=audio%2Fwebm&song=1";

#[derive(Default)]
pub(super) struct FakeMedia {
    /// URLs asked for upstream.
    pub asked: Mutex<Vec<String>>,
}

#[async_trait]
impl Upstream for FakeMedia {
    async fn get(&self, url: &str, range: Option<&str>) -> Result<Audio> {
        self.asked.lock().unwrap().push(url.into());
        // As YouTube answers an URL that ran out.
        let status = if url.contains("expired") { 403 } else { 206 };
        let range = range.unwrap_or("bytes=0-");
        let (start, end) = range
            .strip_prefix("bytes=")
            .unwrap()
            .split_once('-')
            .unwrap();
        let start: usize = start.parse().unwrap();
        let end: usize = end.parse().unwrap_or(BYTES.len() - 1);
        let body = Bytes::from_static(&BYTES[start..=end]);
        Ok(Audio {
            status,
            content_type: Some("audio/webm".into()),
            content_length: Some(body.len().to_string()),
            content_range: Some(format!("bytes {start}-{end}/{}", BYTES.len())),
            body: futures_util::stream::iter([Ok(body)]).boxed(),
        })
    }
}

pub(super) struct FakeSource;

#[async_trait]
impl Source for FakeSource {
    async fn stream(&self, url: &str, aac: bool, fresh: bool) -> Result<StreamInfo> {
        Ok(StreamInfo {
            max: None,
            url: if fresh {
                url.replace("expired", "renewed")
            } else {
                url.into()
            },
            mime_type: if aac {
                "audio/mp4; codecs=\"mp4a.40.2\"".into()
            } else {
                "audio/webm; codecs=\"opus\"".into()
            },
            bitrate: None,
        })
    }
}

#[derive(Default)]
pub(super) struct FakeDesktop(pub Mutex<Vec<CastEvent>>);

impl Desktop for FakeDesktop {
    fn send(&self, event: CastEvent) {
        self.0.lock().unwrap().push(event);
    }
}

impl FakeDesktop {
    pub fn events(&self) -> Vec<(AudioEvent, f64)> {
        self.0
            .lock()
            .unwrap()
            .iter()
            .filter_map(|e| match e {
                CastEvent::Audio {
                    event, position, ..
                } => Some((*event, *position)),
                CastEvent::Lost { .. } => None,
            })
            .collect()
    }

    pub fn lost(&self) -> bool {
        self.0
            .lock()
            .unwrap()
            .iter()
            .any(|e| matches!(e, CastEvent::Lost { .. }))
    }
}

pub(super) async fn until(what: &str, mut done: impl FnMut() -> bool) {
    // Windows takes about two seconds to refuse a connection, and a lost device is
    // only given up on after several refusals.
    for _ in 0..3000 {
        if done() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    panic!("never: {what}");
}

#[derive(Default)]
struct Receiver {
    /// Every payload the sender sent, in order.
    log: Vec<Value>,
    state: &'static str,
    idle_reason: Option<&'static str>,
    position: f64,
    media_session: i64,
    other_app: bool,
}

impl Receiver {
    fn media_status(&self, request: &Value) -> Value {
        let mut media = json!({
            "mediaSessionId": self.media_session,
            "playerState": self.state,
            "currentTime": self.position,
        });
        if let Some(reason) = self.idle_reason {
            media["idleReason"] = json!(reason);
        }
        json!({"type": "MEDIA_STATUS", "requestId": request, "status": [media]})
    }

    fn receiver_status(&self, request: &Value) -> Value {
        let app = if self.other_app { "OTHER" } else { "CC1AD845" };
        json!({"type": "RECEIVER_STATUS", "requestId": request, "status": {
            "applications": [{"appId": app, "transportId": "web-1", "sessionId": "s-1"}],
            "volume": {"level": 0.3, "muted": false},
        }})
    }

    fn answer(&mut self, payload: &Value) -> Option<Value> {
        self.log.push(payload.clone());
        let id = &payload["requestId"];
        match payload["type"].as_str()? {
            "LAUNCH" | "SET_VOLUME" => Some(self.receiver_status(id)),
            "LOAD" => {
                self.media_session += 1;
                self.position = payload["currentTime"].as_f64().unwrap();
                self.state = if payload["autoplay"] == true {
                    "PLAYING"
                } else {
                    "PAUSED"
                };
                self.idle_reason = None;
                Some(self.media_status(id))
            }
            "PLAY" => {
                self.state = "PLAYING";
                Some(self.media_status(id))
            }
            "PAUSE" => {
                self.state = "PAUSED";
                Some(self.media_status(id))
            }
            "SEEK" => {
                self.position = payload["currentTime"].as_f64().unwrap();
                Some(self.media_status(id))
            }
            _ => None,
        }
    }
}

async fn run_receiver(mut stream: DuplexStream, state: Arc<Mutex<Receiver>>) {
    loop {
        let Ok(length) = stream.read_u32().await else {
            return;
        };
        let mut body = vec![0; length as usize];
        stream.read_exact(&mut body).await.unwrap();
        let message = CastMessage::decode(&body).unwrap();
        let payload: Value = serde_json::from_str(&message.payload).unwrap();
        let reply = {
            let mut state = state.lock().unwrap();
            let id = &payload["requestId"];
            // Media and receiver both have a GET_STATUS.
            if payload["type"] != "GET_STATUS" {
                state.answer(&payload)
            } else if message.namespace.ends_with("media") {
                Some(state.media_status(id))
            } else {
                Some(state.receiver_status(id))
            }
        };
        if let Some(reply) = reply {
            let frame = CastMessage {
                source: message.destination,
                destination: message.source,
                namespace: message.namespace,
                payload: reply.to_string(),
            }
            .encode();
            if stream.write_all(&frame).await.is_err() {
                return;
            }
        }
    }
}

struct Rig {
    session: Option<Session>,
    device: Arc<Mutex<Receiver>>,
    receiver: tokio::task::JoinHandle<()>,
    desktop: Arc<FakeDesktop>,
}

async fn proxy(device: &str, media: Arc<FakeMedia>) -> Proxy {
    Proxy::start(
        "127.0.0.1:0".parse().unwrap(),
        device.parse().unwrap(),
        false,
        media,
        Arc::new(FakeSource),
    )
    .await
    .unwrap()
}

fn http() -> reqwest::Client {
    reqwest::Client::builder().no_proxy().build().unwrap()
}

fn load(load_id: u64, url: &str) -> DeskAudio {
    DeskAudio::Load {
        load_id,
        url: url.into(),
    }
}

fn track() -> TrackMeta {
    TrackMeta {
        title: "Song".into(),
        artists: vec!["Artist".into()],
        cover: None,
        duration_sec: 100.0,
    }
}

impl Rig {
    async fn new() -> Self {
        let (ours, theirs) = tokio::io::duplex(4096);
        let device = Arc::new(Mutex::new(Receiver::default()));
        let receiver = tokio::spawn(run_receiver(theirs, device.clone()));
        let renderer = Chromecast::open(ours).await.unwrap();
        let desktop = Arc::new(FakeDesktop::default());
        let media = Arc::new(FakeMedia::default());
        let session = Session::start(
            1,
            Box::new(renderer) as Box<dyn Renderer>,
            proxy("127.0.0.1", media.clone()).await,
            desktop.clone(),
            Duration::from_millis(20),
        );
        Self {
            session: Some(session),
            device,
            receiver,
            desktop,
        }
    }

    fn send(&self, message: DeskAudio) {
        self.session.as_ref().unwrap().send(message, Some(track()));
    }

    fn sent(&self, kind: &str) -> Vec<Value> {
        let log = &self.device.lock().unwrap().log;
        log.iter().filter(|p| p["type"] == kind).cloned().collect()
    }

    /// The address the device was last told to play.
    async fn loaded(&self, count: usize) -> String {
        until("a load", || self.sent("LOAD").len() >= count).await;
        self.sent("LOAD")[count - 1]["media"]["contentId"]
            .as_str()
            .unwrap()
            .to_string()
    }
}

#[tokio::test]
async fn the_device_plays_from_the_proxy_from_where_the_player_was() {
    let rig = Rig::new().await;
    rig.send(load(7, SONG));
    rig.send(DeskAudio::Seek { position: 40.0 });
    rig.send(DeskAudio::Play);
    let url = rig.loaded(1).await;
    let sent = &rig.sent("LOAD")[0];
    assert_eq!(sent["currentTime"], 40.0);
    assert_eq!(sent["autoplay"], true);
    assert_eq!(sent["media"]["contentType"], "audio/webm");
    assert_eq!(sent["media"]["metadata"]["title"], "Song");
    assert!(url.starts_with("http://127.0.0.1:"));
    assert!(!url.contains("googlevideo"));

    let all = http().get(&url).send().await.unwrap();
    assert_eq!(all.status(), 200);
    assert_eq!(all.bytes().await.unwrap(), BYTES);
    let part = http()
        .get(&url)
        .header("Range", "bytes=4-")
        .send()
        .await
        .unwrap();
    assert_eq!(part.status(), 206);
    assert_eq!(part.headers()["content-range"], "bytes 4-9/10");
    let head = http().head(&url).send().await.unwrap();
    assert_eq!(head.status(), 200);
    assert_eq!(head.headers()["content-length"], "10");

    until("playing", || {
        rig.desktop.events().contains(&(AudioEvent::Playing, 40.0))
    })
    .await;
    rig.device.lock().unwrap().position = 55.0;
    until("progress", || {
        rig.desktop
            .events()
            .contains(&(AudioEvent::Timeupdate, 55.0))
    })
    .await;

    rig.send(DeskAudio::Pause);
    until("pause", || !rig.sent("PAUSE").is_empty()).await;
    rig.send(DeskAudio::Volume {
        volume: 0.5,
        muted: false,
    });
    until("volume", || {
        rig.sent("SET_VOLUME")
            .iter()
            .any(|p| p["volume"]["level"] == 0.5)
    })
    .await;
}

#[tokio::test]
async fn a_lost_device_is_reported_after_the_last_position_and_the_proxy_closes() {
    let rig = Rig::new().await;
    rig.send(load(1, SONG));
    rig.send(DeskAudio::Play);
    let url = rig.loaded(1).await;
    rig.device.lock().unwrap().position = 62.0;
    until("progress", || {
        rig.desktop
            .events()
            .contains(&(AudioEvent::Timeupdate, 62.0))
    })
    .await;
    rig.receiver.abort();
    until("lost", || rig.desktop.lost()).await;
    // Nothing moved the position back.
    assert_eq!(rig.desktop.events().last().unwrap().1, 62.0);
    assert!(http().get(&url).send().await.is_err());
}

#[tokio::test]
async fn another_app_taking_the_screen_ends_the_cast() {
    let rig = Rig::new().await;
    rig.send(load(1, SONG));
    rig.loaded(1).await;
    rig.device.lock().unwrap().other_app = true;
    until("lost", || rig.desktop.lost()).await;
    assert!(rig.sent("STOP").is_empty());
}

#[tokio::test]
async fn a_finished_track_is_reported_once_and_can_be_played_again() {
    let rig = Rig::new().await;
    rig.send(load(1, SONG));
    rig.send(DeskAudio::Play);
    rig.loaded(1).await;
    {
        let mut device = rig.device.lock().unwrap();
        device.state = "IDLE";
        device.idle_reason = Some("FINISHED");
    }
    let ended = || {
        rig.desktop
            .events()
            .iter()
            .filter(|e| e.0 == AudioEvent::Ended)
            .count()
    };
    until("ended", || ended() == 1).await;
    tokio::time::sleep(Duration::from_millis(60)).await;
    assert_eq!(ended(), 1);
    // Repeat one.
    rig.send(DeskAudio::Seek { position: 0.0 });
    rig.send(DeskAudio::Play);
    rig.loaded(2).await;
}

#[tokio::test]
async fn only_the_current_load_is_served_and_nothing_after_casting_stops() {
    let mut rig = Rig::new().await;
    rig.send(load(1, SONG));
    let first = rig.loaded(1).await;
    rig.send(load(2, &SONG.replace("song=1", "song=2")));
    let second = rig.loaded(2).await;
    assert_ne!(first, second);
    assert_eq!(http().get(&first).send().await.unwrap().status(), 404);
    assert_eq!(http().get(&second).send().await.unwrap().status(), 200);
    // 128 random bits, not a counter.
    let name = second.rsplit('/').next().unwrap();
    assert_eq!(name.split('.').next().unwrap().len(), 22);
    for wrong in ["/", "/cast/", "/cast/1.webm", "/stream/2"] {
        let url = format!("{}{wrong}", &second[..second.find("/cast/").unwrap()]);
        assert_eq!(
            http().get(url).send().await.unwrap().status(),
            404,
            "{wrong}"
        );
    }
    assert_eq!(http().post(&second).send().await.unwrap().status(), 405);

    rig.session.take();
    until("stop", || !rig.sent("STOP").is_empty()).await;
    assert!(http().get(&second).send().await.is_err());
}

#[tokio::test]
async fn only_the_device_being_cast_to_is_served() {
    let proxy = proxy("192.168.1.9", Arc::default()).await;
    let (url, _) = proxy.publish(SONG).await.unwrap();
    assert_eq!(http().get(url).send().await.unwrap().status(), 403);
}

#[tokio::test]
async fn the_proxy_listens_on_the_local_network_only_and_serves_youtube_only() {
    for bind in ["0.0.0.0:0", "8.8.8.8:0"] {
        let started = Proxy::start(
            bind.parse().unwrap(),
            "192.168.1.9".parse().unwrap(),
            false,
            Arc::new(FakeMedia::default()),
            Arc::new(FakeSource),
        )
        .await;
        assert!(started.is_err(), "{bind}");
    }
    let proxy = proxy("127.0.0.1", Arc::default()).await;
    assert!(proxy.publish("https://192.168.1.1/admin").await.is_err());
}

#[tokio::test]
async fn an_expired_upstream_url_is_renewed_under_the_same_address() {
    let media = Arc::new(FakeMedia::default());
    let proxy = proxy("127.0.0.1", media.clone()).await;
    let (url, _) = proxy
        .publish("https://a.googlevideo.com/expired")
        .await
        .unwrap();
    assert_eq!(http().get(&url).send().await.unwrap().status(), 200);
    assert_eq!(http().get(&url).send().await.unwrap().status(), 200);
    assert_eq!(
        *media.asked.lock().unwrap(),
        [
            "https://a.googlevideo.com/expired",
            "https://a.googlevideo.com/renewed",
            "https://a.googlevideo.com/renewed"
        ]
    );
}

#[test]
fn cast_messages_are_the_protobuf_the_device_expects() {
    let message = CastMessage {
        source: "a".into(),
        destination: "b".into(),
        namespace: "n".into(),
        payload: "{}".into(),
    };
    let bytes = [
        0, 0, 0, 17, 0x08, 0, 0x12, 1, b'a', 0x1a, 1, b'b', 0x22, 1, b'n', 0x28, 0, 0x32, 2, b'{',
        b'}',
    ];
    assert_eq!(message.encode(), bytes);
    assert_eq!(CastMessage::decode(&bytes[4..]), Some(message));
    assert_eq!(CastMessage::decode(&[0x32, 200]), None);
}
