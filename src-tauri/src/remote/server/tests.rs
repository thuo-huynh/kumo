//! A real server on 127.0.0.1, with a fake WebView, frontend build and media server.

use std::sync::Mutex;
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::Message as Frame;

use super::*;
use crate::remote::{DeskAudio, DeskEvent, Desktop, PlayerCommand, Snapshot};

#[derive(Default)]
struct FakeDesktop(Mutex<Vec<DeskEvent>>);

impl Desktop for FakeDesktop {
    fn send(&self, event: DeskEvent) {
        self.0.lock().unwrap().push(event);
    }
}

struct FakeAssets;

impl Assets for FakeAssets {
    fn get(&self, path: &str) -> Option<(Vec<u8>, String)> {
        match path {
            "remote.html" => Some((b"<p>remote</p>".to_vec(), "text/html".into())),
            "assets/app.js" => Some((b"js".to_vec(), "text/javascript".into())),
            _ => None,
        }
    }
}

const BYTES: &[u8] = b"0123456789";

struct FakeUpstream;

#[async_trait]
impl Upstream for FakeUpstream {
    async fn refresh(&self, url: &str) -> Result<String> {
        Ok(url.replace("expired", "fresh"))
    }

    async fn get(&self, url: &str, range: Option<&str>) -> Result<Audio> {
        let start: usize = range
            .and_then(|r| r.strip_prefix("bytes="))
            .and_then(|r| r.split('-').next())
            .and_then(|r| r.parse().ok())
            .unwrap_or(0);
        let body = Bytes::from_static(&BYTES[start..]);
        Ok(Audio {
            status: match range {
                _ if url.contains("expired") => 403,
                Some(_) => 206,
                None => 200,
            },
            content_type: Some("audio/webm".into()),
            content_length: Some(body.len().to_string()),
            content_range: range.map(|_| format!("bytes {start}-9/10")),
            body: futures_util::stream::iter([Ok(body)]).boxed(),
        })
    }
}

struct Rig {
    server: Option<Server>,
    hub: Arc<Hub>,
    desktop: Arc<FakeDesktop>,
    http: reqwest::Client,
    _dir: tempfile::TempDir,
}

impl Rig {
    async fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let desktop = Arc::new(FakeDesktop::default());
        let hub = Hub::new(
            dir.path().join("remote.json"),
            desktop.clone(),
            Duration::from_millis(50),
        );
        let server = start(
            hub.clone(),
            Arc::new(FakeAssets),
            Arc::new(FakeUpstream),
            "127.0.0.1:0".parse().unwrap(),
        )
        .await
        .unwrap();
        let http = reqwest::Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .unwrap();
        Self {
            server: Some(server),
            hub,
            desktop,
            http,
            _dir: dir,
        }
    }

    fn address(&self) -> SocketAddr {
        self.server.as_ref().unwrap().address
    }

    fn url(&self, path: &str) -> String {
        format!("http://{}{path}", self.address())
    }

    async fn get(&self, path: &str, cookie: Option<&str>) -> reqwest::Response {
        let mut request = self.http.get(self.url(path));
        if let Some(cookie) = cookie {
            request = request.header("Cookie", cookie);
        }
        request.send().await.unwrap()
    }

    /// Pairs as a phone would; returns the `Cookie` header it then sends.
    async fn pair(&self) -> String {
        let code = self.hub.new_pairing_code().unwrap();
        let response = self.get(&format!("/pair?code={code}"), None).await;
        assert_eq!(response.status(), 303);
        let cookie = response.headers()["set-cookie"].to_str().unwrap();
        assert!(cookie.contains("HttpOnly"));
        cookie.split(';').next().unwrap().to_string()
    }

    async fn socket(
        &self,
        cookie: Option<&str>,
        origin: Option<&str>,
    ) -> std::result::Result<Phone, u16> {
        let mut request = format!("ws://{}/ws", self.address())
            .into_client_request()
            .unwrap();
        let own = format!("http://{}", self.address());
        let headers = request.headers_mut();
        headers.insert("Origin", origin.unwrap_or(&own).parse().unwrap());
        if let Some(cookie) = cookie {
            headers.insert("Cookie", cookie.parse().unwrap());
        }
        match tokio_tungstenite::connect_async(request).await {
            Ok((socket, _)) => Ok(Phone(socket)),
            Err(tokio_tungstenite::tungstenite::Error::Http(response)) => {
                Err(response.status().as_u16())
            }
            Err(e) => panic!("{e}"),
        }
    }

    fn events(&self) -> Vec<DeskEvent> {
        self.desktop.0.lock().unwrap().clone()
    }

    async fn wait_for(&self, wanted: impl Fn(&DeskEvent) -> bool) {
        for _ in 0..200 {
            if self.events().iter().any(&wanted) {
                return;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        panic!("never arrived; got {:?}", self.events());
    }
}

struct Phone(
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>,
);

impl Phone {
    async fn say(&mut self, message: Value) {
        self.0
            .send(Frame::Text(message.to_string().into()))
            .await
            .unwrap();
    }

    /// The next message of this type, skipping others.
    async fn hear(&mut self, kind: &str) -> Value {
        let found = async {
            while let Some(Ok(frame)) = self.0.next().await {
                if let Frame::Text(text) = frame {
                    let value: Value = serde_json::from_str(&text).unwrap();
                    if value["type"] == kind {
                        return value;
                    }
                }
            }
            panic!("socket closed while waiting for {kind}");
        };
        tokio::time::timeout(Duration::from_secs(2), found)
            .await
            .unwrap_or_else(|_| panic!("no {kind}"))
    }

    async fn closed(&mut self) {
        let drained = async {
            while let Some(Ok(frame)) = self.0.next().await {
                if matches!(frame, Frame::Close(_)) {
                    break;
                }
            }
        };
        tokio::time::timeout(Duration::from_secs(2), drained)
            .await
            .expect("socket stayed open");
    }
}

#[tokio::test]
async fn every_request_without_a_token_is_refused() {
    let rig = Rig::new().await;
    let paired = rig.pair().await;
    for path in [
        "/",
        "/assets/app.js",
        "/stream/1",
        "/ws",
        "/nope",
        "/assets/x",
    ] {
        assert_eq!(rig.get(path, None).await.status(), 401, "{path}");
        let forged = rig.get(path, Some("kumo_remote=guess")).await;
        assert_eq!(forged.status(), 401, "{path}");
    }
    assert_eq!(rig.socket(None, None).await.err(), Some(401));
    let page = rig.get("/", Some(&paired)).await;
    assert_eq!(page.status(), 200);
    assert!(page.headers().contains_key("content-security-policy"));
    assert_eq!(page.text().await.unwrap(), "<p>remote</p>");
    assert_eq!(rig.get("/assets/app.js", Some(&paired)).await.status(), 200);
}

#[tokio::test]
async fn a_pairing_code_works_once_and_only_while_shown() {
    let rig = Rig::new().await;
    assert_eq!(rig.get("/pair?code=", None).await.status(), 401);
    let old = rig.hub.new_pairing_code().unwrap();
    let code = rig.hub.new_pairing_code().unwrap();
    let path = |c: &str| format!("/pair?code={c}");
    assert_eq!(rig.get(&path(&old), None).await.status(), 401);
    assert_eq!(rig.get(&path(&code), None).await.status(), 303);
    assert_eq!(rig.get(&path(&code), None).await.status(), 401);
    assert_eq!(rig.hub.devices().len(), 1);
}

#[tokio::test]
async fn refuses_other_names_other_pages_and_other_methods() {
    let rig = Rig::new().await;
    let cookie = rig.pair().await;
    let rebound = rig
        .http
        .get(rig.url("/"))
        .header("Cookie", &cookie)
        .header("Host", "evil.example")
        .send()
        .await
        .unwrap();
    assert_eq!(rebound.status(), 403);
    let foreign = rig.socket(Some(&cookie), Some("http://evil.example")).await;
    assert_eq!(foreign.err(), Some(403));
    let post = rig
        .http
        .post(rig.url("/"))
        .header("Cookie", &cookie)
        .send()
        .await
        .unwrap();
    assert_eq!(post.status(), 405);
}

#[tokio::test]
async fn a_paired_phone_sees_the_player_and_sends_it_commands() {
    let rig = Rig::new().await;
    let cookie = rig.pair().await;
    rig.hub.publish(Snapshot {
        status: "playing".into(),
        ..Snapshot::default()
    });
    let mut phone = rig.socket(Some(&cookie), None).await.ok().unwrap();
    assert_eq!(phone.hear("state").await["state"]["status"], "playing");
    rig.wait_for(|e| *e == DeskEvent::Clients { count: 1 })
        .await;
    phone
        .say(json!({ "type": "command", "command": { "type": "seek", "position": 42.0 } }))
        .await;
    let seek = DeskEvent::Command {
        command: PlayerCommand::Seek { position: 42.0 },
    };
    rig.wait_for(|e| *e == seek).await;
    // Anything outside the closed set is ignored, IPC command names included.
    phone
        .say(json!({ "type": "invoke", "cmd": "backup_export" }))
        .await;
    phone
        .say(json!({ "type": "command", "command": { "type": "next" } }))
        .await;
    rig.wait_for(|e| {
        *e == DeskEvent::Command {
            command: PlayerCommand::Next,
        }
    })
    .await;
    let commands = rig
        .events()
        .into_iter()
        .filter(|e| matches!(e, DeskEvent::Command { .. }))
        .count();
    assert_eq!(commands, 2);
}

#[tokio::test]
async fn revoking_closes_the_socket_and_kills_the_token() {
    let rig = Rig::new().await;
    let cookie = rig.pair().await;
    let other = rig.pair().await;
    let mut phone = rig.socket(Some(&cookie), None).await.ok().unwrap();
    phone.hear("output").await;
    let devices = rig.hub.devices();
    assert_eq!(devices.len(), 2);
    assert!(devices[0].connected && !devices[1].connected);
    rig.hub.revoke(&devices[0].id).unwrap();
    phone.closed().await;
    assert_eq!(rig.get("/", Some(&cookie)).await.status(), 401);
    assert_eq!(rig.get("/", Some(&other)).await.status(), 200);
}

#[tokio::test]
async fn revoking_the_phone_with_the_sound_pauses_it_and_gives_the_sound_back() {
    let rig = Rig::new().await;
    let cookie = rig.pair().await;
    let mut phone = rig.socket(Some(&cookie), None).await.ok().unwrap();
    phone.say(json!({ "type": "playHere" })).await;
    rig.wait_for(|e| matches!(e, DeskEvent::Output { .. }))
        .await;
    rig.hub.revoke(&rig.hub.devices()[0].id).unwrap();
    phone.hear("pause").await;
    phone.closed().await;
    assert!(rig.hub.output_name().is_none());
    rig.wait_for(|e| {
        *e == DeskEvent::Output {
            name: None,
            keep_playing: false,
        }
    })
    .await;
}

#[tokio::test]
async fn turning_it_off_closes_everything_and_pairings_survive_a_restart() {
    let mut rig = Rig::new().await;
    assert!(!rig.hub.enabled());
    let cookie = rig.pair().await;
    let mut phone = rig.socket(Some(&cookie), None).await.ok().unwrap();
    phone.hear("output").await;
    let address = rig.address();
    drop(rig.server.take());
    phone.closed().await;
    tokio::time::sleep(Duration::from_millis(30)).await;
    let request = rig
        .http
        .get(format!("http://{address}/"))
        .header("Cookie", &cookie);
    if let Ok(response) = request.send().await {
        assert_eq!(response.status(), 403);
    }
    let reloaded = Hub::new(
        rig._dir.path().join("remote.json"),
        rig.desktop.clone(),
        Duration::ZERO,
    );
    let token = cookie.split_once('=').unwrap().1;
    assert!(reloaded.device_of(token).is_some());
    let file = std::fs::read_to_string(rig._dir.path().join("remote.json")).unwrap();
    assert!(!file.contains(token), "only a hash of the token is stored");
}

const AUDIO: &str = "https://rr1.googlevideo.com/videoplayback";

#[tokio::test]
async fn audio_streams_through_kumo_only_to_the_phone_that_is_the_output() {
    let rig = Rig::new().await;
    let cookie = rig.pair().await;
    let other = rig.pair().await;
    let mut phone = rig.socket(Some(&cookie), None).await.ok().unwrap();
    let mut second = rig.socket(Some(&other), None).await.ok().unwrap();
    phone.hear("output").await;
    second.hear("output").await;

    phone.say(json!({ "type": "playHere" })).await;
    assert_eq!(phone.hear("output").await["here"], true);
    assert_eq!(second.hear("output").await["elsewhere"], true);
    rig.wait_for(|e| matches!(e, DeskEvent::Output { name: Some(_), .. }))
        .await;

    let load = DeskAudio::Load {
        load_id: 7,
        url: AUDIO.into(),
    };
    rig.hub.audio(load).unwrap();
    assert_eq!(phone.hear("load").await["url"], "/stream/7");

    let ranged = rig
        .http
        .get(rig.url("/stream/7"))
        .header("Cookie", &cookie)
        .header("Range", "bytes=4-")
        .send()
        .await
        .unwrap();
    assert_eq!(ranged.status(), 206);
    assert_eq!(ranged.headers()["content-range"], "bytes 4-9/10");
    assert_eq!(ranged.text().await.unwrap(), "456789");
    assert_eq!(rig.get("/stream/7", None).await.status(), 401);
    assert_eq!(rig.get("/stream/7", Some(&other)).await.status(), 404);
    assert_eq!(rig.get("/stream/6", Some(&cookie)).await.status(), 404);

    // Reports for the load in hand reach the desktop; stale or foreign ones do not.
    let report = |load: u64, position: f64| {
        json!({ "type": "audio", "loadId": load, "event": "timeupdate",
                "position": position, "duration": 100.0 })
    };
    second.say(report(7, 1.0)).await;
    phone.say(report(6, 2.0)).await;
    phone.say(report(7, 33.0)).await;
    rig.wait_for(|e| matches!(e, DeskEvent::Audio { position, .. } if *position == 33.0))
        .await;
    let reports = rig
        .events()
        .into_iter()
        .filter(|e| matches!(e, DeskEvent::Audio { .. }))
        .count();
    assert_eq!(reports, 1);

    phone.say(json!({ "type": "playThere" })).await;
    rig.wait_for(|e| {
        *e == DeskEvent::Output {
            name: None,
            keep_playing: true,
        }
    })
    .await;
    assert_eq!(rig.get("/stream/7", Some(&cookie)).await.status(), 404);
}

#[tokio::test]
async fn a_phone_that_reconnects_resumes_and_one_that_stays_away_loses_the_sound() {
    let rig = Rig::new().await;
    let cookie = rig.pair().await;
    let mut phone = rig.socket(Some(&cookie), None).await.ok().unwrap();
    phone.say(json!({ "type": "playHere" })).await;
    rig.wait_for(|e| matches!(e, DeskEvent::Output { name: Some(_), .. }))
        .await;
    let load = DeskAudio::Load {
        load_id: 1,
        url: AUDIO.into(),
    };
    rig.hub.audio(load).unwrap();
    rig.hub.audio(DeskAudio::Seek { position: 12.0 }).unwrap();
    rig.hub.audio(DeskAudio::Play).unwrap();
    phone.0.close(None).await.unwrap();

    let mut again = rig.socket(Some(&cookie), None).await.ok().unwrap();
    assert_eq!(again.hear("load").await["loadId"], 1);
    assert_eq!(again.hear("seek").await["position"], 12.0);
    again.hear("play").await;
    tokio::time::sleep(Duration::from_millis(120)).await;
    assert!(
        rig.hub.output_name().is_some(),
        "back within the grace time"
    );

    again.0.close(None).await.unwrap();
    rig.wait_for(|e| {
        *e == DeskEvent::Output {
            name: None,
            keep_playing: false,
        }
    })
    .await;
}

#[tokio::test]
async fn refuses_to_proxy_any_other_address() {
    let rig = Rig::new().await;
    let cookie = rig.pair().await;
    let mut phone = rig.socket(Some(&cookie), None).await.ok().unwrap();
    phone.say(json!({ "type": "playHere" })).await;
    rig.wait_for(|e| matches!(e, DeskEvent::Output { .. }))
        .await;
    let load = DeskAudio::Load {
        load_id: 1,
        url: "https://192.168.1.1/admin".into(),
    };
    assert!(rig.hub.audio(load).is_err());
}

#[tokio::test]
async fn an_expired_stream_url_is_replaced_for_the_phone() {
    let rig = Rig::new().await;
    let cookie = rig.pair().await;
    let mut phone = rig.socket(Some(&cookie), None).await.ok().unwrap();
    phone.say(json!({ "type": "playHere" })).await;
    phone.hear("output").await;
    rig.wait_for(|e| matches!(e, DeskEvent::Output { .. }))
        .await;
    rig.hub
        .audio(DeskAudio::Load {
            load_id: 1,
            url: "https://a.googlevideo.com/expired".into(),
        })
        .unwrap();
    assert_eq!(rig.get("/stream/1", Some(&cookie)).await.status(), 200);
    let device = rig.hub.devices()[0].id.clone();
    let (url, _) = rig.hub.stream_for(&device, 1).unwrap();
    assert_eq!(url, "https://a.googlevideo.com/fresh");
}
