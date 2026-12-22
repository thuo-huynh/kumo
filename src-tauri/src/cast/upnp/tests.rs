//! A fake renderer: an HTTP server on 127.0.0.1 that answers SOAP, under a real session
//! and proxy.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::extract::State as Shared;
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{get, post};
use axum::Router;
use tokio::sync::Notify;

use super::*;
use crate::cast::proxy::Proxy;
use crate::cast::session::Session;
use crate::cast::tests::{until, FakeDesktop, FakeMedia, FakeSource};
use crate::cast::TrackMeta;
use crate::remote::{AudioEvent, DeskAudio};

const DESCRIPTION: &str = r#"<?xml version="1.0"?>
<root xmlns="urn:schemas-upnp-org:device-1-0"><device>
<friendlyName>Kitchen &amp; hall</friendlyName><manufacturer>Acme</manufacturer>
<UDN>uuid:1</UDN><serviceList>
<service><serviceType>urn:schemas-upnp-org:service:AVTransport:1</serviceType><controlURL>/av</controlURL></service>
<service><serviceType>urn:schemas-upnp-org:service:RenderingControl:1</serviceType><controlURL>/rc</controlURL></service>
</serviceList></device></root>"#;

#[derive(Default)]
struct Device {
    /// Action names, in order.
    actions: Vec<String>,
    /// Request bodies, in the same order.
    bodies: Vec<String>,
    state: &'static str,
    uri: String,
    position: f64,
}

impl Device {
    fn count(&self, action: &str) -> usize {
        self.actions.iter().filter(|a| *a == action).count()
    }

    fn body(&self, action: &str) -> &str {
        let at = self.actions.iter().rposition(|a| a == action).unwrap();
        &self.bodies[at]
    }
}

type Fake = Arc<Mutex<Device>>;

async fn control(
    Shared(device): Shared<Fake>,
    headers: HeaderMap,
    body: String,
) -> (StatusCode, String) {
    let action = headers["soapaction"].to_str().unwrap();
    let action = action
        .trim_matches('"')
        .split('#')
        .nth(1)
        .unwrap()
        .to_string();
    let mut device = device.lock().unwrap();
    device.actions.push(action.clone());
    device.bodies.push(body.clone());
    let out = match action.as_str() {
        "SetAVTransportURI" => {
            device.uri = field(&body, "CurrentURI").unwrap();
            device.state = "STOPPED";
            device.position = 0.0;
            String::new()
        }
        "Play" => {
            device.state = "PLAYING";
            String::new()
        }
        "Pause" => {
            device.state = "PAUSED_PLAYBACK";
            String::new()
        }
        "Stop" => {
            device.state = "STOPPED";
            String::new()
        }
        "Seek" => {
            device.position = seconds(&field(&body, "Target").unwrap()).unwrap();
            String::new()
        }
        "GetTransportInfo" => format!(
            "<CurrentTransportState>{}</CurrentTransportState>",
            device.state
        ),
        "GetPositionInfo" => format!(
            "<TrackDuration>0:01:40</TrackDuration><TrackURI>{}</TrackURI><RelTime>{}</RelTime>",
            escape(&device.uri),
            clock(device.position)
        ),
        "GetVolume" => "<CurrentVolume>30</CurrentVolume>".into(),
        "SetVolume" | "SetMute" => String::new(),
        _ => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                "<errorCode>401</errorCode>".into(),
            )
        }
    };
    (
        StatusCode::OK,
        format!("<s:Envelope xmlns:s=\"x\"><s:Body><r>{out}</r></s:Body></s:Envelope>"),
    )
}

struct Rig {
    device: Fake,
    /// Switches the device off.
    stop: Arc<Notify>,
    desktop: Arc<FakeDesktop>,
    session: Option<Session>,
}

impl Rig {
    async fn new() -> Self {
        let device = Fake::default();
        device.lock().unwrap().state = "NO_MEDIA_PRESENT";
        let router = Router::new()
            .route("/d.xml", get(|| async { DESCRIPTION }))
            .route("/av", post(control))
            .route("/rc", post(control))
            .with_state(device.clone());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let location =
            Url::parse(&format!("http://{}/d.xml", listener.local_addr().unwrap())).unwrap();
        let stop = Arc::new(Notify::new());
        let stopped = stop.clone();
        tokio::spawn(async move {
            axum::serve(listener, router)
                .with_graceful_shutdown(async move { stopped.notified().await })
                .await
                .unwrap();
        });
        let mut renderer = Upnp::open(&location).await.unwrap();
        assert_eq!(renderer.current_volume().await.unwrap(), 0.3);
        assert!(renderer.needs_aac());
        let desktop = Arc::new(FakeDesktop::default());
        let proxy = Proxy::start(
            "127.0.0.1:0".parse().unwrap(),
            "127.0.0.1".parse().unwrap(),
            true,
            Arc::new(FakeMedia::default()),
            Arc::new(FakeSource),
        )
        .await
        .unwrap();
        let session = Session::start(
            1,
            Box::new(renderer),
            proxy,
            desktop.clone(),
            Duration::from_millis(20),
        );
        Self {
            device,
            stop,
            desktop,
            session: Some(session),
        }
    }

    fn send(&self, message: DeskAudio) {
        let track = TrackMeta {
            title: "A <b> & \"c\"".into(),
            artists: vec!["Artist".into()],
            cover: None,
            duration_sec: 100.0,
        };
        self.session.as_ref().unwrap().send(message, Some(track));
    }

    async fn play(&self, at: f64) {
        self.send(DeskAudio::Load {
            load_id: 1,
            url: "https://a.googlevideo.com/videoplayback?song=1".into(),
        });
        self.send(DeskAudio::Seek { position: at });
        self.send(DeskAudio::Play);
        until("playing", || self.saw(AudioEvent::Playing)).await;
    }

    fn saw(&self, event: AudioEvent) -> bool {
        self.desktop.events().iter().any(|e| e.0 == event)
    }

    fn set(&self, change: impl FnOnce(&mut Device)) {
        change(&mut self.device.lock().unwrap());
    }
}

#[tokio::test]
async fn loads_from_the_proxy_seeks_once_playing_and_takes_commands() {
    let mut rig = Rig::new().await;
    rig.play(40.0).await;
    {
        let device = rig.device.lock().unwrap();
        assert!(device.uri.starts_with("http://127.0.0.1:"));
        // Speakers are given AAC.
        assert!(device.uri.ends_with(".m4a"));
        let metadata = field(device.body("SetAVTransportURI"), "CurrentURIMetaData").unwrap();
        assert_eq!(field(&metadata, "title").as_deref(), Some("A <b> & \"c\""));
        assert_eq!(field(&metadata, "res"), Some(device.uri.clone()));
        assert_eq!(device.position, 40.0);
    }
    // Never a position before the seek arrived.
    assert!(rig.desktop.events().iter().all(|e| e.1 >= 40.0));
    rig.send(DeskAudio::Pause);
    until("pause", || rig.device.lock().unwrap().count("Pause") == 1).await;
    rig.send(DeskAudio::Volume {
        volume: 0.55,
        muted: true,
    });
    until("volume", || {
        rig.device.lock().unwrap().count("SetMute") == 1
    })
    .await;
    assert_eq!(
        field(
            rig.device.lock().unwrap().body("SetVolume"),
            "DesiredVolume"
        )
        .as_deref(),
        Some("55")
    );
    let stops = rig.device.lock().unwrap().count("Stop");
    rig.session.take();
    until("stop", || rig.device.lock().unwrap().count("Stop") > stops).await;
}

#[tokio::test]
async fn stopping_near_the_end_finishes_the_track() {
    let rig = Rig::new().await;
    rig.play(0.0).await;
    rig.set(|d| d.position = 99.0);
    until("near the end", || {
        rig.desktop
            .events()
            .contains(&(AudioEvent::Timeupdate, 99.0))
    })
    .await;
    rig.set(|d| {
        d.state = "STOPPED";
        d.position = 0.0;
    });
    until("ended", || rig.saw(AudioEvent::Ended)).await;
    assert!(!rig.desktop.lost());
}

#[tokio::test]
async fn being_stopped_taken_over_or_switched_off_loses_the_device_and_keeps_the_position() {
    for how in ["stopped", "taken over", "switched off"] {
        let rig = Rig::new().await;
        rig.play(0.0).await;
        rig.set(|d| d.position = 30.0);
        until("progress", || {
            rig.desktop
                .events()
                .contains(&(AudioEvent::Timeupdate, 30.0))
        })
        .await;
        match how {
            "stopped" => rig.set(|d| d.state = "STOPPED"),
            "taken over" => rig.set(|d| d.uri = "http://other/x.mp3".into()),
            _ => rig.stop.notify_one(),
        }
        until(how, || rig.desktop.lost()).await;
        assert_eq!(rig.desktop.events().last().unwrap().1, 30.0, "{how}");
    }
}

#[test]
fn control_addresses_stay_on_the_device() {
    let location = Url::parse("http://192.168.1.9:1400/d.xml").unwrap();
    let device = parse_description(DESCRIPTION, &location).unwrap();
    assert_eq!(device.name, "Kitchen & hall");
    assert_eq!(device.transport.as_str(), "http://192.168.1.9:1400/av");
    assert!(!device.sonos);
    let elsewhere = DESCRIPTION.replace("/av", "http://192.168.1.1/av");
    assert_eq!(parse_description(&elsewhere, &location), None);
    assert_eq!(parse_description("<root/>", &location), None);
}

#[test]
fn a_sonos_group_is_one_device_led_by_its_coordinator() {
    let state = r#"<ZoneGroupState><ZoneGroups>
      <ZoneGroup Coordinator="R1">
        <ZoneGroupMember UUID="R2" ZoneName="Hall" Location="http://192.168.1.3:1400/d.xml"/>
        <ZoneGroupMember UUID="R1" ZoneName="Kitchen" Location="http://192.168.1.2:1400/d.xml"/>
        <ZoneGroupMember UUID="R3" ZoneName="Kitchen" Invisible="1" Location="http://192.168.1.4:1400/d.xml"/>
      </ZoneGroup>
      <ZoneGroup Coordinator="R4">
        <ZoneGroupMember UUID="R4" ZoneName="Far" Location="http://8.8.8.8:1400/d.xml"/>
      </ZoneGroup>
    </ZoneGroups></ZoneGroupState>"#;
    assert_eq!(
        zone_groups(state),
        [(
            "R1".to_string(),
            "Kitchen + 1".to_string(),
            Url::parse("http://192.168.1.2:1400/d.xml").unwrap()
        )]
    );
}
