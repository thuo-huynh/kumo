//! A host and guests through a broker in memory, which records all it is given.

use super::*;
use crate::blend::{Artist, Favourite, Summary};

type Subscriber = (String, mpsc::Sender<LinkEvent>);

#[derive(Default)]
struct Wire {
    subscribers: Vec<Subscriber>,
    /// Everything the broker could read: topics and payloads.
    log: Vec<(String, Vec<u8>)>,
}

#[derive(Clone, Default)]
struct FakeBroker(Arc<Mutex<Wire>>);

impl FakeBroker {
    fn deliver(&self, topic: &str, payload: Vec<u8>) {
        let mut wire = self.0.lock().unwrap();
        wire.log.push((topic.into(), payload.clone()));
        for (subscribed, tx) in &wire.subscribers {
            if subscribed == topic {
                let _ = tx.try_send(LinkEvent::Message(payload.clone()));
            }
        }
    }

    fn log(&self) -> Vec<(String, Vec<u8>)> {
        self.0.lock().unwrap().log.clone()
    }
}

#[async_trait]
impl Link for FakeBroker {
    async fn publish(&self, topic: &str, payload: Vec<u8>) -> Result<()> {
        self.deliver(topic, payload);
        Ok(())
    }
    async fn close(&self) {}
}

impl Broker for FakeBroker {
    fn open(&self, topic: &str) -> Result<(Arc<dyn Link>, mpsc::Receiver<LinkEvent>)> {
        let (tx, rx) = mpsc::channel(64);
        tx.try_send(LinkEvent::Connected).ok();
        self.0.lock().unwrap().subscribers.push((topic.into(), tx));
        Ok((Arc::new(self.clone()), rx))
    }
}

#[derive(Default)]
struct Events(Mutex<Vec<JamEvent>>);

impl Desktop for Events {
    fn send(&self, event: JamEvent) {
        self.0.lock().unwrap().push(event);
    }
}

impl Events {
    fn all(&self) -> Vec<JamEvent> {
        self.0.lock().unwrap().clone()
    }

    fn requests(&self) -> Vec<(String, bool)> {
        self.all()
            .into_iter()
            .filter_map(|e| match e {
                JamEvent::Request { track, next, .. } => Some((track.video_id, next)),
                _ => None,
            })
            .collect()
    }

    fn room(&self) -> Option<RoomState> {
        self.all().into_iter().rev().find_map(|e| match e {
            JamEvent::Room { room } => Some(room),
            _ => None,
        })
    }
}

async fn settle() {
    tokio::time::sleep(Duration::from_millis(20)).await;
}

fn track(id: &str) -> Track {
    Track {
        video_id: id.into(),
        title: format!("Secret title {id}"),
        artists: vec!["Secret artist".into()],
        artist_id: None,
        album: None,
        duration_sec: 200,
        thumbnail_url: Some("https://lh3.googleusercontent.com/x".into()),
        explicit: false,
    }
}

struct Party {
    broker: FakeBroker,
    host: Jam,
    host_events: Arc<Events>,
    guest: Jam,
    guest_events: Arc<Events>,
    code: String,
}

async fn party(permission: Permission) -> Party {
    let broker = FakeBroker::default();
    let host_events = Arc::new(Events::default());
    let guest_events = Arc::new(Events::default());
    let host = Jam::new(Arc::new(broker.clone()), host_events.clone());
    let guest = Jam::new(Arc::new(broker.clone()), guest_events.clone());
    let code = host.host("Secret host", permission).await.unwrap();
    settle().await;
    guest.join(&code, "Secret guest").await.unwrap();
    settle().await;
    Party {
        broker,
        host,
        host_events,
        guest,
        guest_events,
        code,
    }
}

#[tokio::test]
async fn a_guest_sees_what_the_host_plays() {
    let p = party(Permission::Add).await;
    assert!(p.host_events.all().contains(&JamEvent::Guests {
        guests: vec!["Secret guest".into()]
    }));
    let playback = Playback {
        track: Some(track("abc")),
        up_next: vec![track("def")],
        playing: true,
        position_sec: 12.0,
        speed: 1.0,
    };
    p.host.publish(playback.clone()).await.unwrap();
    settle().await;
    let room = p.guest_events.room().unwrap();
    assert_eq!(room.host, "Secret host");
    assert_eq!(room.playback.track, playback.track);
    assert_eq!(room.playback.up_next, playback.up_next);
    assert!(room.playback.position_sec >= 12.0 && room.playback.position_sec < 13.0);
}

#[tokio::test]
async fn the_broker_reads_neither_names_nor_music_nor_the_code() {
    let p = party(Permission::PlayNext).await;
    p.host
        .publish(Playback {
            track: Some(track("videoid1234")),
            ..Playback::default()
        })
        .await
        .unwrap();
    p.guest.add(track("videoid5678"), false).await.unwrap();
    settle().await;
    p.guest.leave().await;
    p.host.leave().await;
    let log = p.broker.log();
    assert!(log.len() >= 6, "{}", log.len());
    let secrets = [
        "Secret",
        "videoid",
        "googleusercontent",
        "\"type\"",
        &p.code[4..20],
    ];
    for (topic, payload) in &log {
        let seen = format!("{topic} {}", String::from_utf8_lossy(payload));
        for secret in secrets {
            assert!(!seen.contains(secret), "{secret} on the wire");
        }
    }
}

#[tokio::test]
async fn the_host_enforces_what_guests_may_do() {
    let p = party(Permission::Listen).await;
    p.guest.add(track("a"), false).await.unwrap();
    settle().await;
    assert!(p.host_events.requests().is_empty());
    assert!(p.guest_events.all().contains(&JamEvent::Denied));

    p.host.set_permission(Permission::Add).await.unwrap();
    p.guest.add(track("b"), false).await.unwrap();
    p.guest.add(track("c"), true).await.unwrap();
    settle().await;
    assert_eq!(p.host_events.requests(), [("b".to_string(), false)]);

    p.host.set_permission(Permission::PlayNext).await.unwrap();
    p.guest.add(track("d"), true).await.unwrap();
    settle().await;
    assert_eq!(
        p.host_events.requests().last().unwrap(),
        &("d".into(), true)
    );
    // A guest cannot grant itself anything.
    assert!(p.guest.set_permission(Permission::PlayNext).await.is_err());
    assert!(p.guest.publish(Playback::default()).await.is_err());
}

#[tokio::test]
async fn replayed_and_forged_messages_do_nothing() {
    let p = party(Permission::Add).await;
    p.guest.add(track("a"), false).await.unwrap();
    settle().await;
    let log = p.broker.log();
    for (topic, payload) in &log {
        p.broker.deliver(topic, payload.clone());
    }
    p.broker
        .deliver(&log[0].0, b"not sealed at all, just noise".to_vec());
    settle().await;
    assert_eq!(p.host_events.requests().len(), 1);
}

#[tokio::test]
async fn text_from_a_stranger_is_checked_before_it_reaches_the_app() {
    let p = party(Permission::Add).await;
    let mut bad = track("../../etc");
    p.guest.add(bad.clone(), false).await.unwrap();
    bad.video_id = "ok".into();
    bad.title = "x".repeat(5000);
    bad.thumbnail_url = Some("https://192.168.1.1/admin".into());
    p.guest.add(bad, false).await.unwrap();
    settle().await;
    let tracks: Vec<Track> = p
        .host_events
        .all()
        .into_iter()
        .filter_map(|e| match e {
            JamEvent::Request { track, .. } => Some(track),
            _ => None,
        })
        .collect();
    assert_eq!(tracks.len(), 1);
    assert_eq!(tracks[0].title.len(), 300);
    assert_eq!(tracks[0].thumbnail_url, None);
}

#[tokio::test]
async fn guests_cannot_flood_the_queue() {
    let p = party(Permission::Add).await;
    for i in 0..ADDS + 5 {
        p.guest.add(track(&format!("t{i}")), false).await.unwrap();
    }
    settle().await;
    assert_eq!(p.host_events.requests().len(), ADDS);
}

#[tokio::test]
async fn leaving_is_announced_and_the_host_leaving_ends_the_room() {
    let p = party(Permission::Add).await;
    p.guest.leave().await;
    settle().await;
    assert_eq!(
        p.host_events.all().last().unwrap(),
        &JamEvent::Guests { guests: vec![] }
    );
    assert!(p.guest.add(track("a"), false).await.is_err());
    p.guest.join(&p.code, "Again").await.unwrap();
    settle().await;
    p.host.leave().await;
    settle().await;
    assert!(p.guest_events.all().contains(&JamEvent::Ended));
}

fn taste(id: &str) -> Summary {
    Summary {
        artists: vec![Artist {
            name: "Secret artist".into(),
            weight: 1.0,
        }],
        tracks: vec![Favourite {
            track: track(id),
            weight: 1.0,
        }],
    }
}

fn blends(events: &Events) -> Vec<Blend> {
    events
        .all()
        .into_iter()
        .filter_map(|e| match e {
            JamEvent::Blend { blend } => Some(blend),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn a_blend_waits_for_both_and_both_get_the_same_one() {
    let p = party(Permission::Listen).await;
    p.guest.blend(taste("guests")).await.unwrap();
    settle().await;
    assert!(p.host_events.all().contains(&JamEvent::BlendOffer {
        from: "Secret guest".into()
    }));
    assert!(blends(&p.host_events).is_empty() && blends(&p.guest_events).is_empty());

    p.host.blend(taste("hosts")).await.unwrap();
    settle().await;
    let made = blends(&p.host_events);
    assert_eq!(made, blends(&p.guest_events));
    assert_eq!(made.len(), 1);
    assert_eq!(made[0].names, ["Secret host", "Secret guest"]);
    assert_eq!(made[0].score, 70);
    assert_eq!(made[0].tracks.len(), 2);
    // The broker carried it sealed.
    for (_, payload) in p.broker.log() {
        assert!(!String::from_utf8_lossy(&payload).contains("Secret artist"));
    }
}

#[tokio::test]
async fn the_host_agreeing_first_shares_nothing_until_the_guest_does() {
    let p = party(Permission::Add).await;
    let sent = p.broker.log().len();
    p.host.blend(taste("hosts")).await.unwrap();
    settle().await;
    assert_eq!(p.broker.log().len(), sent);
    p.guest.blend(taste("guests")).await.unwrap();
    settle().await;
    assert_eq!(blends(&p.guest_events).len(), 1);
}

#[tokio::test]
async fn consent_does_not_pass_to_whoever_joins_next_and_three_is_too_many() {
    let p = party(Permission::Add).await;
    p.host.blend(taste("hosts")).await.unwrap();
    p.guest.leave().await;
    settle().await;
    assert!(p.host.blend(taste("hosts")).await.is_err());

    let other_events = Arc::new(Events::default());
    let other = Jam::new(Arc::new(p.broker.clone()), other_events.clone());
    other.join(&p.code, "Other").await.unwrap();
    settle().await;
    other.blend(taste("others")).await.unwrap();
    settle().await;
    assert!(blends(&p.host_events).is_empty() && blends(&other_events).is_empty());

    p.guest.join(&p.code, "Back").await.unwrap();
    settle().await;
    assert!(p.host.blend(taste("hosts")).await.is_err());
    other.blend(taste("others")).await.unwrap();
    settle().await;
    assert!(other_events.all().contains(&JamEvent::BlendRefused));
}

#[tokio::test]
async fn the_room_counts_on_at_the_speed_the_host_plays() {
    let p = party(Permission::Add).await;
    let playback = Playback {
        track: Some(track("abc")),
        playing: true,
        position_sec: 10.0,
        speed: 4.0,
        ..Playback::default()
    };
    p.host.publish(playback).await.unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    p.host.set_permission(Permission::Add).await.unwrap();
    settle().await;
    let room = p.guest_events.room().unwrap().playback;
    assert_eq!(room.speed, 4.0);
    assert!(room.position_sec >= 11.2, "{}", room.position_sec);
}

#[test]
fn a_host_that_says_no_speed_plays_at_the_normal_one() {
    let old = r#"{"track":null,"upNext":[],"playing":false,"positionSec":0}"#;
    let playback: Playback = serde_json::from_str(old).unwrap();
    assert_eq!(playback.speed, 1.0);
}

#[tokio::test]
async fn guests_who_left_make_room_for_new_ones() {
    let p = party(Permission::Add).await;
    for i in 0..MAX_GUESTS + 2 {
        p.guest.join(&p.code, &format!("Guest {i}")).await.unwrap();
        settle().await;
    }
    assert_eq!(
        p.host_events.all().last().unwrap(),
        &JamEvent::Guests {
            guests: vec![format!("Guest {}", MAX_GUESTS + 1)]
        }
    );
}

#[test]
fn a_track_that_is_not_on_youtube_never_reaches_the_room() {
    assert!(clean_track(track("abc")).is_some());
    for id in ["local:1", "pod:1:2", "book:47:1", "radio:x"] {
        assert!(clean_track(track(id)).is_none(), "{id}");
    }
}
