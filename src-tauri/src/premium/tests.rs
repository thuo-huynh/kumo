use super::*;
use crate::stream::{CachedResolver, StreamResolver};
use serde_json::json;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

const YT: &str = ".youtube.com";

fn cookies() -> Cookies {
    Cookies::from_jar([("SAPISID", "sapi", YT), ("SID", "sid", YT)]).unwrap()
}

#[test]
fn only_a_signed_in_youtube_jar_counts() {
    let jar = [
        ("SAPISID", "a", ".google.com"),
        ("SID", "b", ".google.com"),
        ("SID", "c", "evilyoutube.com"),
        ("__Secure-3PSID", "d", ".youtube.com.evil.test"),
    ];
    assert!(Cookies::from_jar(jar).is_none());
    // A visitor's jar, and one with a value that would split the header.
    assert!(Cookies::from_jar([("VISITOR_INFO1_LIVE", "v", YT)]).is_none());
    assert!(Cookies::from_jar([("SAPISID", "a; x=y", YT), ("SID", "b", YT)]).is_none());
    let kept = Cookies::from_jar([
        ("SAPISID", "a", YT),
        ("SID", "b", "youtube.com"),
        ("PREF", "c", "music.youtube.com"),
        ("NID", "no", ".google.com"),
    ])
    .unwrap();
    assert_eq!(kept.header(), "SAPISID=a; SID=b; PREF=c");
    assert_eq!(format!("{kept:?}"), "Cookies(redacted)");
}

#[test]
fn signs_the_request_with_every_sid_cookie_there_is() {
    let jar = [
        ("SAPISID", "sapi", YT),
        ("__Secure-1PAPISID", "one", YT),
        ("__Secure-3PAPISID", "three", YT),
        ("SID", "s", YT),
    ];
    assert_eq!(
        Cookies::from_jar(jar).unwrap().authorization(1_700_000_000),
        "SAPISIDHASH 1700000000_0a437a65d6a73bad6195364e47fcc960d8cd47d9 \
         SAPISID1PHASH 1700000000_da24a2c934790185633fc7b6b66bd84107f1999e \
         SAPISID3PHASH 1700000000_7761b97c35f7260402cc05c3109e7bd1aa1ebeca"
    );
}

/// Stands in for DPAPI: reversible, and nothing readable in the output.
struct FakeVault(bool);

impl Vault for FakeVault {
    fn available(&self) -> bool {
        self.0
    }
    fn seal(&self, plain: &[u8]) -> Result<Vec<u8>> {
        Ok(plain.iter().map(|b| b ^ 0x5a).collect())
    }
    fn open(&self, sealed: &[u8]) -> Result<Vec<u8>> {
        self.seal(sealed)
    }
}

fn store(dir: &std::path::Path, available: bool) -> Store {
    Store::new(dir.join("session.bin"), Box::new(FakeVault(available)))
}

#[test]
fn the_session_is_kept_sealed_and_sign_out_deletes_it() {
    let dir = tempfile::tempdir().unwrap();
    let kept = store(dir.path(), true);
    assert!(kept.load().is_none());
    kept.save(cookies()).unwrap();
    let on_disk = std::fs::read(dir.path().join("session.bin")).unwrap();
    assert!(!on_disk.windows(4).any(|w| w == b"sapi"));
    assert_eq!(
        store(dir.path(), true).load().unwrap().header(),
        cookies().header()
    );
    kept.clear().unwrap();
    assert!(kept.load().is_none());
    assert!(!dir.path().join("session.bin").exists());
    kept.clear().unwrap();
}

#[test]
fn without_a_vault_nothing_is_written() {
    let dir = tempfile::tempdir().unwrap();
    let none = store(dir.path(), false);
    assert!(none.save(cookies()).is_err());
    assert!(!dir.path().join("session.bin").exists());
}

fn answer(formats: serde_json::Value) -> serde_json::Value {
    json!({
        "playabilityStatus": { "status": "OK" },
        "responseContext": { "serviceTrackingParams": [
            { "service": "GFEEDBACK", "params": [{ "key": "logged_in", "value": "1" }] }
        ] },
        "streamingData": { "adaptiveFormats": formats }
    })
}

fn format(itag: u32) -> serde_json::Value {
    json!({ "itag": itag, "mimeType": "audio/webm; codecs=\"opus\"", "bitrate": itag * 100,
            "signatureCipher": "s=x&sp=sig&url=https%3A%2F%2Fa.googlevideo.com%2Fv" })
}

#[test]
fn takes_only_the_premium_formats_opus_first() {
    let pick = |formats| pick_format(&answer(formats)).map(|f| f.itag);
    assert_eq!(
        pick(json!([format(251), format(141), format(774)])),
        Ok(774)
    );
    assert_eq!(pick(json!([format(251), format(141)])), Ok(141));
    assert_eq!(
        pick(json!([format(251), format(140)])),
        Err(Miss::Unavailable)
    );
    let mut flattened = format(774);
    flattened["isDrc"] = json!(true);
    assert_eq!(pick(json!([flattened, format(141)])), Ok(141));
}

#[test]
fn tells_a_refused_session_from_a_failure() {
    let mut out = answer(json!([format(774)]));
    out["responseContext"]["serviceTrackingParams"][0]["params"][0]["value"] = json!("0");
    assert_eq!(pick_format(&out).map(|f| f.itag), Err(Miss::Refused));
    let mut unplayable = answer(json!([format(774)]));
    unplayable["playabilityStatus"]["status"] = json!("UNPLAYABLE");
    assert_eq!(pick_format(&unplayable).map(|f| f.itag), Err(Miss::Failed));
    assert_eq!(pick_format(&json!({})).map(|f| f.itag), Err(Miss::Failed));
}

#[test]
fn accepts_only_a_solved_googlevideo_address() {
    let raw = Some("abc");
    assert!(solved(
        "https://r1.googlevideo.com/videoplayback?n=xyz",
        raw
    ));
    assert!(solved("https://r1.googlevideo.com/videoplayback", None));
    assert!(!solved(
        "https://r1.googlevideo.com/videoplayback?n=abc",
        raw
    ));
    assert!(!solved(
        "https://r1.googlevideo.com/videoplayback?n=enhanced_except_1",
        raw
    ));
    assert!(!solved(
        "http://r1.googlevideo.com/videoplayback?n=xyz",
        raw
    ));
    assert!(!solved("https://evil.test/videoplayback?n=xyz", raw));
}

struct Anonymous;

#[async_trait]
impl StreamResolver for Anonymous {
    async fn resolve(&self, video_id: &str) -> Result<StreamInfo> {
        Ok(StreamInfo {
            url: format!("anon:{video_id}"),
            mime_type: "audio/webm".into(),
            bitrate: Some(140_000),
            max: None,
        })
    }
}

#[derive(Default)]
struct FakeSource {
    calls: AtomicUsize,
    miss: Mutex<Option<Miss>>,
    itag: Mutex<u32>,
    listened: Mutex<Vec<String>>,
}

#[async_trait]
impl Source for Arc<FakeSource> {
    async fn premium(
        &self,
        cookies: &Cookies,
        video_id: &str,
    ) -> std::result::Result<StreamInfo, Miss> {
        assert_eq!(cookies.header(), super::tests::cookies().header());
        let call = self.calls.fetch_add(1, Ordering::SeqCst);
        if let Some(miss) = *self.miss.lock().unwrap() {
            return Err(miss);
        }
        let itag = *self.itag.lock().unwrap();
        Ok(StreamInfo {
            url: format!("https://x.googlevideo.com/{video_id}?itag={itag}&c={call}"),
            mime_type: "audio/webm".into(),
            bitrate: Some(256_000),
            max: None,
        })
    }

    async fn listened(&self, _: &Cookies, video_id: &str) -> std::result::Result<(), Miss> {
        self.listened.lock().unwrap().push(video_id.to_string());
        self.miss.lock().unwrap().map_or(Ok(()), Err)
    }
}

fn play(video_id: &str, duration_sec: u32, listened_sec: u32, started_at: i64) -> Play {
    serde_json::from_value(json!({
        "track": { "videoId": video_id, "title": "t", "artists": [], "durationSec": duration_sec },
        "startedAt": started_at, "listenedSec": listened_sec, "finished": false,
    }))
    .unwrap()
}

#[tokio::test]
async fn a_listen_goes_to_the_history_once_and_only_past_the_mark() {
    let rig = rig(true);
    rig.max.listened(&play("a", 200, 100, 1)).await;
    rig.max.listened(&play("a", 30, 30, 2)).await;
    for not_youtube in ["local:1", "radio:1", "pod:1:1", "book:1:1"] {
        rig.max.listened(&play(not_youtube, 200, 200, 3)).await;
    }
    assert!(rig.source.listened.lock().unwrap().is_empty());
    rig.max.listened(&play("a", 200, 101, 4)).await;
    // The same listen again, when the song has ended.
    rig.max.listened(&play("a", 200, 200, 4)).await;
    rig.max.listened(&play("a", 200, 200, 5)).await;
    rig.max.listened(&play("b", 6000, 240, 6)).await;
    assert_eq!(*rig.source.listened.lock().unwrap(), ["a", "a", "b"]);
}

#[tokio::test]
async fn a_refused_session_is_told_until_it_works_again() {
    let signed_out = rig(false);
    signed_out.max.listened(&play("a", 200, 200, 1)).await;
    assert!(signed_out.source.listened.lock().unwrap().is_empty());
    let rig = rig(true);
    *rig.source.miss.lock().unwrap() = Some(Miss::Refused);
    rig.max.listened(&play("a", 200, 200, 1)).await;
    assert!(rig.max.refused());
    rig.max.sign_in(cookies()).unwrap();
    assert!(!rig.max.refused());
}

#[test]
fn cookies_go_only_to_the_address_youtube_counts_playbacks_at() {
    let report = |url: &str| {
        let mut answer = answer(json!([]));
        answer["playbackTracking"] = json!({ "videostatsPlaybackUrl": { "baseUrl": url } });
        playback_report(&answer).map(|url| url.to_string())
    };
    let good = "https://s.youtube.com/api/stats/playback?docid=a";
    assert_eq!(report(good).as_deref(), Ok(good));
    for bad in [
        "http://s.youtube.com/api/stats/playback",
        "https://s.youtube.com.evil.test/api/stats/playback",
        "https://www.youtube.com/redirect?q=x",
        "",
    ] {
        assert_eq!(report(bad), Err(Miss::Unavailable), "{bad}");
    }
}

struct Rig {
    _dir: tempfile::TempDir,
    source: Arc<FakeSource>,
    max: Max<Arc<FakeSource>>,
    streams: CachedResolver<Anonymous>,
}

fn rig(signed_in: bool) -> Rig {
    let dir = tempfile::tempdir().unwrap();
    let store = Arc::new(store(dir.path(), true));
    if signed_in {
        store.save(cookies()).unwrap();
    }
    let source = Arc::new(FakeSource::default());
    *source.itag.lock().unwrap() = 774;
    Rig {
        max: Max::new(store, source.clone()),
        source,
        streams: CachedResolver::new(Anonymous, Duration::from_secs(60), 4),
        _dir: dir,
    }
}

impl Rig {
    async fn play(&self, on: bool, fresh: bool) -> StreamInfo {
        self.max
            .resolve(&self.streams, on, "a", fresh)
            .await
            .unwrap()
    }
}

#[tokio::test]
async fn nothing_is_signed_unless_signed_in_and_max_is_on() {
    for (signed_in, on) in [(false, true), (true, false), (false, false)] {
        let rig = rig(signed_in);
        let stream = rig.play(on, false).await;
        assert_eq!((stream.url.as_str(), stream.max), ("anon:a", None));
        assert_eq!(rig.source.calls.load(Ordering::SeqCst), 0);
    }
}

#[tokio::test]
async fn max_is_served_cached_and_known_for_its_video() {
    let rig = rig(true);
    let first = rig.play(true, false).await;
    assert_eq!(first.max, Some(MaxState::Max));
    assert_eq!(rig.play(true, false).await, first);
    assert_eq!(rig.source.calls.load(Ordering::SeqCst), 1);
    assert_eq!(rig.streams.video_of(&first.url).as_deref(), Some("a"));
    assert!(rig.max.issued(&first.url));
    // Turning Max off serves the anonymous stream again.
    assert_eq!(rig.play(false, false).await.url, "anon:a");
}

#[tokio::test]
async fn a_miss_falls_back_says_why_and_is_asked_again() {
    let rig = rig(true);
    for (miss, said) in [
        (Miss::Refused, MaxState::Refused),
        (Miss::Unavailable, MaxState::Unavailable),
        (Miss::Failed, MaxState::Failed),
    ] {
        *rig.source.miss.lock().unwrap() = Some(miss);
        let stream = rig.play(true, false).await;
        assert_eq!((stream.url.as_str(), stream.max), ("anon:a", Some(said)));
    }
    *rig.source.miss.lock().unwrap() = None;
    assert_eq!(rig.play(true, false).await.max, Some(MaxState::Max));
}

#[tokio::test]
async fn a_retry_after_a_playback_failure_does_not_repeat_the_max_url() {
    let rig = rig(true);
    rig.play(true, false).await;
    let retry = rig.play(true, true).await;
    assert_eq!(
        (retry.url.as_str(), retry.max),
        ("anon:a", Some(MaxState::Failed))
    );
}

#[tokio::test]
async fn signing_out_forgets_the_cached_url() {
    let rig = rig(true);
    rig.play(true, false).await;
    rig.max.sign_out().unwrap();
    assert_eq!(rig.play(true, false).await.url, "anon:a");
}

/// The engine asks again from a byte offset, so it must get the same format back.
#[tokio::test]
async fn refreshing_a_url_keeps_its_format() {
    let rig = rig(true);
    let playing = rig.play(true, false).await.url;
    let renewed = rig.max.refresh(&rig.streams, &playing).await.unwrap();
    assert_ne!(renewed, playing);
    assert!(renewed.contains("itag=774"));
    *rig.source.itag.lock().unwrap() = 141;
    assert!(rig.max.refresh(&rig.streams, &renewed).await.is_err());
    *rig.source.miss.lock().unwrap() = Some(Miss::Failed);
    assert!(rig.max.refresh(&rig.streams, &renewed).await.is_err());
    let anon = rig.streams.resolve("b", false).await.unwrap().url;
    assert_eq!(
        rig.max.refresh(&rig.streams, &anon).await.unwrap(),
        "anon:b"
    );
}
