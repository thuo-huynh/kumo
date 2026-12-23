//! The engine core: fixtures and commands in, frames and events out, no device.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use kumo_lib::engine::analysis::Analysis;
use kumo_lib::engine::core::{Archive, Core, Event, Processor};
use kumo_lib::engine::media::{FetchError, Limits, Network, Part};
use kumo_lib::engine::runtime::{self, Command, Report};
use kumo_lib::engine::sink::Sink;
use kumo_lib::engine::sound::{Sound, Transition};
use kumo_lib::error::{AppError, Code};

const OPUS: &[u8] = include_bytes!("fixtures/audio/steps.webm");
const AAC: &[u8] = include_bytes!("fixtures/audio/steps.m4a");
const QUIET: &[u8] = include_bytes!("fixtures/audio/quiet.webm");
const TAILED: &[u8] = include_bytes!("fixtures/audio/tail.webm");
const BEAT122: &[u8] = include_bytes!("fixtures/audio/beat122.webm");
const BEAT128: &[u8] = include_bytes!("fixtures/audio/beat128.webm");
const MP3: &[u8] = include_bytes!("fixtures/audio/local.mp3");
const MP3_44: &[u8] = include_bytes!("fixtures/audio/steps.mp3");
const MP3_22: &[u8] = include_bytes!("fixtures/audio/steps-22.mp3");
const FLAC: &[u8] = include_bytes!("fixtures/audio/local.flac");
const M4A: &[u8] = include_bytes!("fixtures/audio/local.m4a");
const ALAC: &[u8] = include_bytes!("fixtures/audio/local-alac.m4a");
const WAV: &[u8] = include_bytes!("fixtures/audio/local.wav");
const RATE: u32 = 48_000;
const LIMITS: Limits = Limits {
    chunk: 4096,
    keep: 64,
    retries: &[Duration::from_millis(1), Duration::from_millis(1)],
};

/// Serves the fixture named by the URL.
#[derive(Default)]
struct Files {
    /// The byte offsets asked for.
    asked: Mutex<Vec<u64>>,
}

impl Network for Files {
    fn fetch(&self, url: &str, start: u64, len: u64) -> Result<Part, FetchError> {
        self.asked.lock().unwrap().push(start);
        let file = match url {
            "opus" => OPUS,
            "aac" => AAC,
            "quiet" => QUIET,
            "tail" => TAILED,
            "beat122" => BEAT122,
            "beat128" => BEAT128,
            "mp3" => MP3,
            "mp3-44" => MP3_44,
            "mp3-22" => MP3_22,
            "flac" => FLAC,
            "m4a" => M4A,
            "alac" => ALAC,
            "wav" => WAV,
            "junk" => &[7u8; 9000],
            _ => return Err(FetchError::Failed("no such file".into())),
        };
        let from = (start as usize).min(file.len());
        let to = (from + len as usize).min(file.len());
        Ok(Part {
            bytes: file[from..to].to_vec(),
            total: file.len() as u64,
        })
    }

    fn refresh(&self, _url: &str) -> Result<String, AppError> {
        Err(AppError::new(Code::Stream, "no other URL"))
    }
}

fn core(network: Arc<dyn Network>) -> Core {
    Core::new(network, LIMITS, RATE)
}

fn playing(url: &str) -> Core {
    let mut core = core(Arc::new(Files::default()));
    core.load(url.into());
    core.play();
    core
}

/// Renders until `seconds` of frames came out, or the stream ended or failed.
fn render(core: &mut Core, seconds: f64) -> (Vec<f32>, Vec<Event>) {
    let wanted = (seconds * f64::from(core.rate())) as usize * 2;
    let (mut out, mut events) = (Vec::new(), Vec::new());
    let mut block = [0.0f32; 960];
    let deadline = Instant::now() + Duration::from_secs(10);
    while out.len() < wanted {
        let len = block.len().min(wanted - out.len());
        let frames = core.render(&mut block[..len]);
        out.extend_from_slice(&block[..frames * 2]);
        events.extend(core.take_events());
        if events
            .iter()
            .any(|e| matches!(e, Event::Ended | Event::Failed(_)))
        {
            break;
        }
        if frames == 0 {
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(Instant::now() < deadline, "stuck: {events:?}");
    }
    (out, events)
}

/// The tone in `seconds..seconds + 0.2` of the frames, from the left channel.
fn hertz(frames: &[f32], seconds: f64) -> f64 {
    let from = (seconds * f64::from(RATE)) as usize * 2;
    let window: Vec<f32> = frames[from..from + RATE as usize / 5 * 2]
        .iter()
        .step_by(2)
        .copied()
        .collect();
    let rises = window.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0);
    rises.count() as f64 * 5.0
}

fn has(events: &[Event], wanted: fn(&Event) -> bool) -> bool {
    events.iter().any(wanted)
}

#[test]
fn decodes_opus_and_aac_to_the_output_rate_and_ends() {
    for url in ["opus", "aac"] {
        let mut core = playing(url);
        let (frames, events) = render(&mut core, 20.0);
        let seconds = frames.len() as f64 / 2.0 / f64::from(RATE);
        assert!((seconds - 12.0).abs() < 0.1, "{url}: {seconds}");
        assert!((core.duration() - 12.0).abs() < 0.1, "{url}");
        for second in [0, 3, 11] {
            let expected = 200.0 * f64::from(second + 1);
            let heard = hertz(&frames, f64::from(second) + 0.4);
            assert!((heard - expected).abs() <= 10.0, "{url} {second}: {heard}");
        }
        // Both channels carry the mono source.
        assert!(frames.chunks(2).all(|f| f[0] == f[1]), "{url}");
        assert!(has(&events, |e| matches!(e, Event::LoadedMetadata)));
        assert!(has(&events, |e| matches!(e, Event::Playing)));
        assert!(matches!(events.last(), Some(Event::Ended)), "{events:?}");
        assert!(!core.is_playing());

        // Play after the end starts over.
        core.play();
        let (frames, _) = render(&mut core, 0.5);
        assert!((hertz(&frames, 0.2) - 200.0).abs() <= 10.0, "{url}");
    }
}

#[test]
fn seeks_forward_and_back_to_the_asked_position() {
    for url in ["opus", "aac"] {
        let mut core = playing(url);
        render(&mut core, 0.5);
        for target in [8.3, 2.3, 10.3, 0.0] {
            core.seek(target);
            assert_eq!(core.position(), target);
            let (frames, events) = render(&mut core, 0.5);
            let expected = 200.0 * (target.floor() + 1.0);
            let heard = hertz(&frames, 0.2);
            assert!(
                (heard - expected).abs() <= 10.0,
                "{url} {target}: {heard} Hz"
            );
            assert!((core.position() - target - 0.5).abs() < 0.01);
            assert!(has(&events, |e| matches!(e, Event::Playing)));
        }
        // The next tone starts where it should, to within a few hundredths.
        core.seek(4.0 - 0.3);
        let (frames, _) = render(&mut core, 0.6);
        let at = |from: f64| {
            let from = (from * f64::from(RATE)) as usize;
            let rises = (from..from + 2400)
                .filter(|&i| frames[i * 2] <= 0.0 && frames[i * 2 + 2] > 0.0)
                .count();
            rises * 20
        };
        assert!(at(0.2).abs_diff(800) <= 40, "{url}: {}", at(0.2));
        assert!(at(0.35).abs_diff(1000) <= 40, "{url}: {}", at(0.35));
        core.seek(99.0);
        let (_, events) = render(&mut core, 1.0);
        assert!(has(&events, |e| matches!(e, Event::Ended)), "{url}");
    }
}

/// Files of the listener's own: three seconds of the same steps, at 16 kHz.
#[test]
fn decodes_and_seeks_the_formats_of_local_files() {
    for url in ["mp3", "flac", "m4a", "alac", "wav"] {
        let mut core = playing(url);
        let (frames, events) = render(&mut core, 5.0);
        let seconds = frames.len() as f64 / 2.0 / f64::from(RATE);
        println!("{url}: {seconds} {}", core.duration());
        assert!((seconds - 3.0).abs() < 0.03, "{url}: {seconds}");
        assert!((core.duration() - 3.0).abs() < 0.1, "{url}");
        assert!(matches!(events.last(), Some(Event::Ended)), "{events:?}");
        for target in [2.3, 1.3, 0.0] {
            core.seek(target);
            core.play();
            let (frames, _) = render(&mut core, 0.5);
            let expected = 200.0 * (target.floor() + 1.0);
            let heard = hertz(&frames, 0.2);
            assert!((heard - expected).abs() <= 10.0, "{url} {target}: {heard}");
        }
        // The next one runs on without a gap.
        let mut core = playing(url);
        core.prepare(Some(url.into()), Transition::default());
        let (joined, _) = render(&mut core, 8.0);
        assert!(joined == [whole(url), whole(url)].concat(), "{url}");
        // Nor does the encoder's delay come first.
        assert!(joined[..96].iter().any(|s| s.abs() > 0.1), "{url}");
    }
}

/// A podcast is long: going on in the middle must not read all that comes before.
#[test]
fn an_mp3_of_one_bitrate_is_entered_right_where_it_is_wanted() {
    struct Gap(Files);
    impl Network for Gap {
        fn fetch(&self, url: &str, start: u64, len: u64) -> Result<Part, FetchError> {
            if (12_000..24_000).contains(&start) {
                return Err(FetchError::Network("not here".into()));
            }
            self.0.fetch(url, start, len)
        }
        fn refresh(&self, url: &str) -> Result<String, AppError> {
            self.0.refresh(url)
        }
    }
    for url in ["mp3-44", "mp3-22"] {
        let mut core = core(Arc::new(Gap(Files::default())));
        core.load(url.into());
        core.seek(9.7);
        core.play();
        let (frames, events) = render(&mut core, 0.6);
        assert!(
            !has(&events, |e| matches!(e, Event::Failed(_))),
            "{url}: {events:?}"
        );
        assert!(
            (core.duration() - 12.0).abs() < 0.2,
            "{url}: {}",
            core.duration()
        );
        // The tone changes at 10 s, to within a few hundredths.
        for (from, expected) in [(0.05, 2000.0), (0.34, 2200.0)] {
            let heard = hertz(&frames, from);
            assert!((heard - expected).abs() <= 20.0, "{url} {from}: {heard}");
        }
    }
}

#[test]
fn a_paused_core_says_nothing_and_resumes_where_it_was() {
    let mut core = playing("opus");
    render(&mut core, 0.5);
    core.pause();
    let mut block = [0.0f32; 960];
    assert_eq!(core.render(&mut block), 0);
    assert_eq!(core.position(), 0.5);
    core.play();
    let (_, events) = render(&mut core, 0.5);
    assert!(has(&events, |e| matches!(e, Event::Playing)));
    assert_eq!(core.position(), 1.0);
}

#[test]
fn unreadable_and_missing_audio_fail() {
    for url in ["junk", "nothing"] {
        let mut core = playing(url);
        let (frames, events) = render(&mut core, 1.0);
        assert!(frames.is_empty());
        let Some(Event::Failed(error)) = events.last() else {
            panic!("{url}: {events:?}");
        };
        assert_eq!(error.code, Code::Stream, "{url}");
        assert!(!core.is_loading());
    }
}

/// What an equalizer or the visualizer feed will do.
struct Halve(Arc<Mutex<usize>>);

impl Processor for Halve {
    fn process(&mut self, frames: &mut [f32]) {
        *self.0.lock().unwrap() += frames.len() / 2;
        frames.iter_mut().for_each(|s| *s *= 0.5);
    }
}

#[test]
fn processors_see_and_change_every_frame() {
    let seen = Arc::new(Mutex::new(0));
    let mut plain = playing("opus");
    let mut core = playing("opus");
    core.add_processor(Box::new(Halve(seen.clone())));
    let (loud, _) = render(&mut plain, 0.5);
    let (quiet, _) = render(&mut core, 0.5);
    assert_eq!(*seen.lock().unwrap(), RATE as usize / 2);
    assert!(loud.iter().zip(&quiet).all(|(a, b)| a * 0.5 == *b));
}

/// Plays 100 ms each time the engine asks for room.
struct Memory {
    queued: Arc<Mutex<usize>>,
    played: Arc<Mutex<usize>>,
}

impl Sink for Memory {
    fn rate(&self) -> u32 {
        RATE
    }
    fn free(&self) -> usize {
        let mut queued = self.queued.lock().unwrap();
        let heard = (*queued).min(4800);
        *queued -= heard;
        *self.played.lock().unwrap() += heard;
        9600 - *queued
    }
    fn queued(&self) -> usize {
        *self.queued.lock().unwrap()
    }
    fn write(&mut self, frames: &[f32]) {
        *self.queued.lock().unwrap() += frames.len() / 2;
    }
    fn flush(&mut self) {
        *self.queued.lock().unwrap() = 0;
    }
    fn set_paused(&mut self, _: bool) {}
    fn idle(&mut self) {}
    fn set_volume(&mut self, _: f32) {}
    fn broken(&self) -> bool {
        false
    }
}

#[test]
fn the_engine_thread_reports_what_is_heard_and_ends_after_the_last_of_it() {
    let played = Arc::new(Mutex::new(0));
    let (report, reports) = std::sync::mpsc::channel();
    let heard = played.clone();
    let commands = runtime::spawn(
        Arc::new(Files::default()),
        move |_: &kumo_lib::engine::sink::Want| {
            Ok(Box::new(Memory {
                queued: Default::default(),
                played: heard.clone(),
            }) as Box<dyn Sink>)
        },
        move |r: Report| {
            let _ = report.send(r);
        },
    );
    let send = |c| commands.send(c).unwrap();
    send(Command::Load {
        url: "opus".into(),
        session: 7,
    });
    send(Command::Play);
    let mut all = Vec::new();
    let next = |all: &mut Vec<Report>| {
        let report = reports.recv_timeout(Duration::from_secs(10)).unwrap();
        all.push(report.clone());
        report
    };
    while next(&mut all).kind != "ended" {}
    assert!(all.iter().all(|r| r.session == 7));
    for kind in ["loadedmetadata", "durationchange", "playing", "timeupdate"] {
        assert!(all.iter().any(|r| r.kind == kind), "{kind}");
    }
    let last = all.last().unwrap();
    assert!((last.position - 12.0).abs() < 0.1, "{}", last.position);
    assert!((*played.lock().unwrap() as f64 / f64::from(RATE) - 12.0).abs() < 0.1);
    assert!(all
        .windows(2)
        .all(|w| w[1].position >= w[0].position - 0.25));

    send(Command::Seek {
        seconds: 6.0,
        session: 8,
    });
    send(Command::Play);
    let report = loop {
        let report = next(&mut all);
        if report.session == 8 && report.kind == "timeupdate" {
            break report;
        }
    };
    assert!(
        (5.99..=12.1).contains(&report.position),
        "{}",
        report.position
    );
}

/// The URL "old" stops working after `good` bytes, and `refresh` gives `new`.
struct Expiring {
    files: Files,
    good: u64,
    new: &'static str,
}

impl Network for Expiring {
    fn fetch(&self, url: &str, start: u64, len: u64) -> Result<Part, FetchError> {
        if url != "old" {
            return self.files.fetch(url, start, len);
        }
        if start >= self.good {
            return Err(FetchError::Expired);
        }
        self.files.fetch("opus", start, len)
    }

    fn refresh(&self, url: &str) -> Result<String, AppError> {
        assert_eq!(url, "old");
        Ok(self.new.into())
    }
}

#[test]
fn a_url_that_stops_working_midway_is_replaced_and_play_carries_on() {
    // The same audio again, then another encoding of it with another length.
    for new in ["opus", "aac"] {
        let mut core = core(Arc::new(Expiring {
            files: Files::default(),
            good: 6 * LIMITS.chunk,
            new,
        }));
        core.load("old".into());
        core.play();
        let (frames, events) = render(&mut core, 20.0);
        assert!(!has(&events, |e| matches!(e, Event::Failed(_))), "{new}");
        let seconds = frames.len() as f64 / 2.0 / f64::from(RATE);
        assert!((seconds - 12.0).abs() < 0.1, "{new}: {seconds}");
        for second in 0..12 {
            let expected = 200.0 * f64::from(second + 1);
            let heard = hertz(&frames, f64::from(second) + 0.4);
            assert!((heard - expected).abs() <= 10.0, "{new} {second}: {heard}");
        }
    }
}

/// Every answer takes a moment, so the order of requests shows.
#[derive(Default)]
struct Slow(Files);

impl Network for Slow {
    fn fetch(&self, url: &str, start: u64, len: u64) -> Result<Part, FetchError> {
        std::thread::sleep(Duration::from_millis(2));
        self.0.fetch(url, start, len)
    }

    fn refresh(&self, url: &str) -> Result<String, AppError> {
        self.0.refresh(url)
    }
}

#[test]
fn a_far_seek_asks_for_that_part_and_not_for_what_is_before_it() {
    for (url, file) in [("opus", OPUS), ("aac", AAC)] {
        let network = Arc::new(Slow::default());
        // Little read-ahead: four chunks.
        let limits = Limits { keep: 8, ..LIMITS };
        let mut core = Core::new(network.clone(), limits, RATE);
        // Decoding ahead would read the middle before the seek is asked for.
        core.set_hold(0.0);
        core.load(url.into());
        core.play();
        render(&mut core, 0.2);
        core.seek(10.2);
        let (frames, _) = render(&mut core, 0.4);
        assert!((hertz(&frames, 0.1) - 2200.0).abs() <= 20.0, "{url}");
        let asked = network.0.asked.lock().unwrap();
        let length = file.len() as u64;
        let middle = asked
            .iter()
            .filter(|&&at| at > length * 2 / 5 && at < length * 3 / 5)
            .count();
        assert_eq!(middle, 0, "{url} of {length}: {asked:?}");
        assert!(asked.iter().any(|&at| at > length * 7 / 10), "{url}");
    }
}

/// Fails the first `times` requests in the middle of the file, from `after` on, or every
/// one. The end stays reachable: that is where WebM keeps its index.
struct Flaky {
    files: Files,
    after: u64,
    times: Mutex<u32>,
}

impl Network for Flaky {
    fn fetch(&self, url: &str, start: u64, len: u64) -> Result<Part, FetchError> {
        if start >= self.after && start < OPUS.len() as u64 - 2 * LIMITS.chunk {
            let mut times = self.times.lock().unwrap();
            if *times > 0 {
                *times -= 1;
                return Err(FetchError::Network("offline".into()));
            }
        }
        self.files.fetch(url, start, len)
    }

    fn refresh(&self, url: &str) -> Result<String, AppError> {
        self.files.refresh(url)
    }
}

#[test]
fn a_dropped_network_is_retried_and_then_reported() {
    let flaky = |times| {
        Arc::new(Flaky {
            files: Files::default(),
            after: 5 * LIMITS.chunk,
            times: Mutex::new(times),
        })
    };
    let mut core = core(flaky(2));
    core.load("opus".into());
    core.play();
    let (frames, events) = render(&mut core, 20.0);
    assert!(matches!(events.last(), Some(Event::Ended)), "{events:?}");
    assert!(frames.len() > 11 * RATE as usize * 2);

    let network = flaky(u32::MAX);
    let mut core = self::core(network.clone());
    core.load("opus".into());
    core.play();
    let (frames, events) = render(&mut core, 20.0);
    let Some(Event::Failed(error)) = events.last() else {
        panic!("{events:?}");
    };
    assert_eq!(
        (error.code, error.message.as_str()),
        (Code::Network, "offline")
    );
    assert!(!frames.is_empty(), "what arrived still played");

    // Once the network is back, a seek tries again.
    *network.times.lock().unwrap() = 0;
    core.seek(8.0);
    core.play();
    let (_, events) = render(&mut core, 20.0);
    assert!(matches!(events.last(), Some(Event::Ended)), "{events:?}");
}

fn rms(frames: &[f32], seconds: f64) -> f64 {
    let from = (seconds * f64::from(RATE)) as usize * 2;
    let window = &frames[from..from + RATE as usize / 5 * 2];
    let sum: f64 = window.iter().map(|&s| f64::from(s) * f64::from(s)).sum();
    (sum / window.len() as f64).sqrt()
}

fn sound(eq: [f32; 10]) -> Sound {
    Sound {
        eq,
        ..Sound::default()
    }
}

#[test]
fn the_equalizer_changes_its_band_and_leaves_the_others() {
    let mut plain = playing("opus");
    let mut cut = playing("opus");
    let mut eq = [0.0; 10];
    eq[5] = -12.0; // 1 kHz, the tone of the fifth second.
    cut.set_sound(&sound(eq));
    let (flat, _) = render(&mut plain, 12.0);
    let (shaped, _) = render(&mut cut, 12.0);
    let change =
        |second: f64| 20.0 * (rms(&shaped, second + 0.4) / rms(&flat, second + 0.4)).log10();
    assert!((change(4.0) + 12.0).abs() < 0.5, "{}", change(4.0));
    for far in [0.0, 11.0] {
        assert!(change(far).abs() < 2.0, "{far}: {}", change(far));
    }

    // Flat again, the signal is what it was.
    let mut again = playing("opus");
    again.set_sound(&sound(eq));
    again.set_sound(&sound([0.0; 10]));
    let (out, _) = render(&mut again, 1.0);
    assert_eq!(out[..], flat[..out.len()]);
}

#[test]
fn a_new_equalizer_setting_glides_in_without_a_click() {
    let mut plain = playing("opus");
    let mut core = playing("opus");
    let (flat, _) = render(&mut plain, 0.8);
    let (mut out, _) = render(&mut core, 0.4);
    core.set_sound(&sound([-12.0; 10]));
    out.extend(render(&mut core, 0.4).0);
    let steps = |frames: &[f32]| {
        frames
            .chunks(2)
            .map(|f| f[0])
            .collect::<Vec<_>>()
            .windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .fold(0.0f32, f32::max)
    };
    assert!(steps(&out) <= steps(&flat) * 1.05);
    assert!(rms(&out, 0.6) < rms(&flat, 0.6) * 0.5);
}

/// Loads `url` with `sound`, waits for its measurement, then plays it all.
fn normalized(url: &str, normalize: bool) -> Vec<f32> {
    let mut core = core(Arc::new(Files::default()));
    core.set_sound(&Sound {
        normalize,
        ..Sound::default()
    });
    core.load(url.into());
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        core.render(&mut []);
        if !core.is_measuring() && !core.is_loading() {
            break;
        }
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(1));
    }
    core.play();
    render(&mut core, 20.0).0
}

#[test]
fn normalization_brings_a_loud_and_a_quiet_track_together_without_clipping() {
    let loud = normalized("opus", true);
    let quiet = normalized("quiet", true);
    let level = |frames: &[f32]| 20.0 * rms(frames, 4.4).log10();
    let before = level(&normalized("opus", false)) - level(&normalized("quiet", false));
    let after = level(&loud) - level(&quiet);
    assert!(before > 12.0, "{before}");
    assert!(after.abs() < 3.5, "{after}");
    assert!(loud.iter().chain(&quiet).all(|s| s.abs() <= 1.0));

    // Off, the signal is exactly what was decoded.
    let mut plain = playing("opus");
    let (decoded, _) = render(&mut plain, 20.0);
    assert_eq!(normalized("opus", false), decoded);
}

/// All of `url`, from the start.
fn whole(url: &str) -> Vec<f32> {
    render(&mut playing(url), 30.0).0
}

#[test]
fn encoder_delay_and_padding_are_not_played() {
    // Opus says how much to discard; 12 s come out to the sample.
    assert_eq!(whole("opus").len(), 12 * RATE as usize * 2);
    // AAC starts with 1024 samples of delay, and its padding is silence.
    let aac = whole("aac");
    let frames = aac.len() as i64 / 2;
    assert!((frames - 12 * i64::from(RATE)).abs() < 300, "{frames}");
    // The first tone is there from the first millisecond.
    assert!(rms(&aac, 0.0) > 0.3);
    assert!(aac[..96].iter().any(|s| s.abs() > 0.2));
}

#[test]
fn the_prepared_stream_follows_without_a_gap() {
    for (first, second) in [("opus", "aac"), ("aac", "quiet")] {
        let apart = [whole(first), whole(second)].concat();
        let mut core = playing(first);
        core.prepare(Some(second.into()), Transition::default());
        let (joined, events) = render(&mut core, 40.0);
        assert_eq!(joined.len(), apart.len(), "{first} {second}");
        assert!(joined == apart, "{first} {second}");
        let advanced = events
            .iter()
            .filter(|e| matches!(e, Event::Advanced { .. }))
            .count();
        assert_eq!(advanced, 1);
        assert!(matches!(events.last(), Some(Event::Ended)));
    }
}

#[test]
fn a_prepared_stream_can_be_changed_or_taken_back() {
    let mut core = playing("opus");
    core.prepare(Some("aac".into()), Transition::default());
    render(&mut core, 1.0);
    core.prepare(Some("quiet".into()), Transition::default());
    let (out, _) = render(&mut core, 40.0);
    assert_eq!(out.len(), 19 * RATE as usize * 2);

    let mut core = playing("opus");
    core.prepare(Some("aac".into()), Transition::default());
    render(&mut core, 1.0);
    core.prepare(None, Transition::default());
    let (out, events) = render(&mut core, 40.0);
    assert_eq!(out.len(), 11 * RATE as usize * 2);
    assert!(!has(&events, |e| matches!(e, Event::Advanced { .. })));

    // One that cannot be read is left to the usual load.
    let mut core = playing("opus");
    core.prepare(Some("junk".into()), Transition::default());
    let (_, events) = render(&mut core, 40.0);
    assert!(matches!(events.last(), Some(Event::Ended)), "{events:?}");
}

#[test]
fn silence_at_the_end_of_a_track_is_left_out() {
    // 2 s of tone and 3 s of nothing.
    let out = whole("tail");
    let seconds = out.len() as f64 / 2.0 / f64::from(RATE);
    assert!((seconds - 2.0).abs() < 0.1, "{seconds}");
}

#[test]
fn the_engine_thread_says_when_the_next_track_is_the_one_heard() {
    let (report, reports) = std::sync::mpsc::channel();
    let commands = runtime::spawn(
        Arc::new(Files::default()),
        move |_: &kumo_lib::engine::sink::Want| {
            Ok(Box::new(Memory {
                queued: Default::default(),
                played: Default::default(),
            }) as Box<dyn Sink>)
        },
        move |r: Report| {
            let _ = report.send(r);
        },
    );
    let send = |c| commands.send(c).unwrap();
    send(Command::Load {
        url: "opus".into(),
        session: 1,
    });
    send(Command::Prepare {
        url: Some("quiet".into()),
        session: 2,
        transition: Transition::default(),
    });
    send(Command::Play);
    let mut all = Vec::new();
    while all.last().is_none_or(|r: &Report| r.kind != "ended") {
        all.push(reports.recv_timeout(Duration::from_secs(10)).unwrap());
    }
    let at = all.iter().position(|r| r.kind == "advanced").unwrap();
    assert!(all[..at].iter().all(|r| r.session == 1));
    assert!(all[at..].iter().all(|r| r.session == 2));
    // The one before ran to its end; the new one starts at its own start.
    assert!(all[..at]
        .iter()
        .all(|r| r.duration == 0.0 || r.duration > 11.0));
    assert!(all[at].position < 0.3, "{:?}", all[at]);
    assert!((all[at].duration - 8.0).abs() < 0.1, "{:?}", all[at]);
    assert!((all.last().unwrap().position - 8.0).abs() < 0.1);
}

fn crossfade(seconds: f64) -> Transition {
    Transition {
        crossfade: seconds,
        ..Transition::default()
    }
}

#[test]
fn a_crossfade_lasts_as_long_as_asked_along_an_equal_power_curve() {
    let (first, second) = (whole("opus"), whole("quiet"));
    for seconds in [2.0, 11.5] {
        // Never more than half of the Track coming in , which says 8.008 s.
        let fade = (f64::min(seconds, 8.008 / 2.0) * f64::from(RATE)) as usize;
        let mut core = playing("opus");
        core.prepare(Some("quiet".into()), crossfade(seconds));
        let (mixed, events) = render(&mut core, 40.0);
        let (first_frames, second_frames) = (first.len() / 2, second.len() / 2);
        assert_eq!(mixed.len() / 2, first_frames + second_frames - fade);
        let start = first_frames - fade;
        for i in 0..mixed.len() / 2 {
            let expected = if i < start {
                first[i * 2]
            } else if i < first_frames {
                let angle = (i - start) as f32 / fade as f32 * std::f32::consts::FRAC_PI_2;
                first[i * 2] * angle.cos() + second[(i - start) * 2] * angle.sin()
            } else {
                second[(i - start) * 2]
            };
            assert!((mixed[i * 2] - expected).abs() < 1e-5, "{seconds} at {i}");
        }
        assert!(has(&events, |e| matches!(e, Event::Advanced { .. })));
    }
}

#[test]
fn seeking_or_loading_during_a_crossfade_leaves_one_track_playing() {
    for seek in [true, false] {
        let mut core = playing("opus");
        core.prepare(Some("quiet".into()), crossfade(4.0));
        // A second into the fade.
        render(&mut core, 9.0);
        if seek {
            core.seek(1.0);
        } else {
            core.load("quiet".into());
            core.play();
        }
        let (out, _) = render(&mut core, 1.0);
        let mut alone = playing("quiet");
        if seek {
            alone.seek(1.0);
        }
        assert_eq!(out, render(&mut alone, 1.0).0, "seek: {seek}");
    }
}

#[test]
fn speed_changes_how_long_a_track_takes_and_not_its_pitch() {
    for speed in [0.75, 1.5, 2.0] {
        let mut core = playing("opus");
        core.set_speed(speed);
        let (frames, events) = render(&mut core, 30.0);
        let seconds = frames.len() as f64 / 2.0 / f64::from(RATE);
        assert!((seconds - 12.0 / speed).abs() < 0.1, "{speed}: {seconds}");
        for second in [1, 5, 9] {
            // The tone of that second of the Track, heard sooner or later.
            let expected = 200.0 * f64::from(second + 1);
            let heard = hertz(&frames, (f64::from(second) + 0.5) / speed - 0.1);
            assert!(
                (heard - expected).abs() <= expected * 0.03,
                "{speed} {second}: {heard}"
            );
        }
        assert!(matches!(events.last(), Some(Event::Ended)));
    }
}

#[test]
fn position_is_in_track_time_and_normal_speed_returns_without_a_gap() {
    let mut core = playing("opus");
    core.set_speed(2.0);
    render(&mut core, 2.0);
    assert!((core.position() - 4.0).abs() < 0.1, "{}", core.position());
    core.set_speed(1.0);
    let (frames, _) = render(&mut core, 1.0);
    assert!((core.position() - 5.0).abs() < 0.1, "{}", core.position());
    assert!((hertz(&frames, 0.5) - 1000.0).abs() <= 10.0);
    core.seek(8.0);
    core.set_speed(1.5);
    render(&mut core, 1.0);
    assert!((core.position() - 9.5).abs() < 0.1, "{}", core.position());
}

#[derive(Default, Clone)]
struct Kept(Arc<Mutex<HashMap<String, Analysis>>>);

impl Archive for Kept {
    fn known(&self, url: &str) -> Option<Analysis> {
        self.0.lock().unwrap().get(url).copied()
    }

    fn keep(&self, url: &str, analysis: &Analysis) {
        self.0.lock().unwrap().insert(url.into(), *analysis);
    }
}

#[test]
fn what_is_heard_is_analysed_once_and_kept() {
    let kept = Kept::default();
    // Read-ahead enough for the whole file, as the real limits are for a song.
    let limits = Limits {
        keep: 256,
        ..LIMITS
    };
    let mut core = Core::new(Arc::new(Files::default()), limits, RATE);
    core.load("beat122".into());
    core.set_archive(Box::new(kept.clone()));
    core.prepare(Some("beat128".into()), Transition::default());
    let deadline = Instant::now() + Duration::from_secs(20);
    let mut block = [0.0f32; 960];
    core.pause();
    while kept.0.lock().unwrap().len() < 2 {
        core.render(&mut block);
        std::thread::sleep(Duration::from_millis(1));
        assert!(Instant::now() < deadline);
    }
    let first = kept.0.lock().unwrap()["beat122"];
    assert!((first.bpm.unwrap() - 122.0).abs() < 0.3, "{first:?}");
    assert!((first.downbeat.unwrap() - 0.35).abs() < 0.03, "{first:?}");
    assert_eq!(first.key, Some(0), "C major");
    let second = kept.0.lock().unwrap()["beat128"];
    assert!((second.bpm.unwrap() - 128.0).abs() < 0.3, "{second:?}");

    // What is known is not measured again: nothing new is kept.
    kept.0.lock().unwrap().get_mut("beat122").unwrap().bpm = Some(1.0);
    let mut core = playing("beat122");
    core.set_archive(Box::new(kept.clone()));
    core.render(&mut block);
    while core.is_measuring() {
        std::thread::sleep(Duration::from_millis(1));
        core.render(&mut block);
        assert!(Instant::now() < deadline);
    }
    assert_eq!(kept.0.lock().unwrap()["beat122"].bpm, Some(1.0));
}

const AUTO_MIX: Transition = Transition {
    crossfade: 0.0,
    auto_mix: true,
};

/// Plays `first` into `second`, both analysed before the start.
fn transition(first: &str, second: &str, transition: Transition) -> (Vec<f32>, Vec<Event>) {
    let limits = Limits {
        keep: 256,
        ..LIMITS
    };
    let mut core = Core::new(Arc::new(Files::default()), limits, RATE);
    core.set_archive(Box::new(Kept::default()));
    core.load(first.into());
    core.prepare(Some(second.into()), transition);
    let deadline = Instant::now() + Duration::from_secs(30);
    let mut block = [0.0f32; 960];
    loop {
        core.render(&mut block);
        std::thread::sleep(Duration::from_millis(1));
        assert!(Instant::now() < deadline);
        if !core.is_measuring() && !core.is_loading() {
            break;
        }
    }
    core.play();
    render(&mut core, 80.0)
}

/// Seconds at which a burst at `hz` starts.
fn clicks(frames: &[f32], hz: f64) -> Vec<f64> {
    const SIZE: usize = 480;
    const HOP: usize = 48;
    let left: Vec<f32> = frames.iter().step_by(2).copied().collect();
    let turn = std::f64::consts::TAU * hz / f64::from(RATE);
    let mut found = Vec::new();
    let mut quiet = 100;
    for start in (0..left.len().saturating_sub(SIZE)).step_by(HOP) {
        let (mut re, mut im) = (0.0, 0.0);
        for (i, &s) in left[start..start + SIZE].iter().enumerate() {
            re += f64::from(s) * (turn * i as f64).cos();
            im += f64::from(s) * (turn * i as f64).sin();
        }
        if 2.0 * re.hypot(im) / SIZE as f64 > 0.08 {
            if quiet > 50 {
                found.push((start + SIZE / 2) as f64 / f64::from(RATE));
            }
            quiet = 0;
        } else {
            quiet += 1;
        }
    }
    found
}

#[test]
fn automix_lines_the_beats_of_both_tracks_up_on_a_bar() {
    let (out, events) = transition("beat128", "beat122", AUTO_MIX);
    assert!(has(&events, |e| matches!(e, Event::Advanced { .. })));
    assert!(matches!(events.last(), Some(Event::Ended)));
    let (leaving, coming) = (clicks(&out, 1000.0), clicks(&out, 3000.0));
    // The overlap: from the first click of the new one to the last of the old.
    let (from, to) = (coming[0], *leaving.last().unwrap());
    assert!(to - from > 5.0, "{from} to {to}");
    let shared: Vec<f64> = coming.iter().copied().filter(|&t| t <= to).collect();
    assert!(shared.len() > 10, "{shared:?}");
    for beat in &shared {
        let nearest = leaving
            .iter()
            .map(|t| (t - beat).abs())
            .fold(f64::MAX, f64::min);
        assert!(nearest < 0.03, "{beat}: {nearest}");
    }
    // The bass (a thump on each downbeat) stays on the bars of the one going out, also
    // once it is the new one's: they share their bars, not only their beats.
    let bar = 240.0 / 128.0;
    let thumps: Vec<f64> = clicks(&out, 70.0)
        .into_iter()
        .filter(|&t| t > from && t < from + 8.0 * bar)
        .collect();
    assert!(thumps.len() >= 6, "{thumps:?}");
    for thump in thumps {
        let off = (thump - 0.2).rem_euclid(bar);
        assert!(off.min(bar - off) < 0.06, "{thump}: {off}");
    }
    // Afterwards the new one is back at its own tempo.
    let beats = &coming[coming.len() - 8..];
    let spacing = (beats[7] - beats[0]) / 7.0;
    assert!((spacing - 60.0 / 122.0).abs() < 0.003, "{spacing}");
}

#[test]
fn automix_without_a_sure_beat_is_a_plain_crossfade() {
    let (mixed, _) = transition("beat128", "quiet", AUTO_MIX);
    let (faded, _) = transition("beat128", "quiet", crossfade(6.0));
    assert!(mixed == faded);
    assert!(mixed.len() < (34 + 8) * RATE as usize * 2);
}

/// Keeps what passed this place on the way out.
struct Record(Arc<Mutex<Vec<f32>>>);

impl Processor for Record {
    fn process(&mut self, frames: &mut [f32]) {
        self.0.lock().unwrap().extend_from_slice(frames);
    }
}

#[test]
fn the_equalizer_sits_after_headphone_correction_and_before_crossfeed() {
    let [before, after]: [Arc<Mutex<Vec<f32>>>; 2] = Default::default();
    let mut core = playing("quiet");
    // Added the other way round: the place does not depend on the order of the calls.
    core.add_processor(Box::new(Record(after.clone())));
    core.add_correction(Box::new(Record(before.clone())));
    core.set_sound(&Sound {
        eq: [-12.0; 10],
        ..Sound::default()
    });
    render(&mut core, 1.0);
    let energy = |frames: &[f32]| frames.iter().map(|s| f64::from(*s).powi(2)).sum::<f64>();
    let (into, out) = (
        energy(&before.lock().unwrap()),
        energy(&after.lock().unwrap()),
    );
    assert!(out < into * 0.5, "{out} {into}");
}

/// Notes which threads it is asked on; the real one waits for the database.
#[derive(Default, Clone)]
struct Asked(Arc<Mutex<Vec<std::thread::ThreadId>>>);

impl Archive for Asked {
    fn known(&self, _url: &str) -> Option<Analysis> {
        self.0.lock().unwrap().push(std::thread::current().id());
        None
    }

    fn keep(&self, _url: &str, _analysis: &Analysis) {
        self.0.lock().unwrap().push(std::thread::current().id());
    }
}

#[test]
fn the_archive_is_never_used_on_the_thread_that_makes_sound() {
    let asked = Asked::default();
    let limits = Limits {
        keep: 256,
        ..LIMITS
    };
    let mut core = Core::new(Arc::new(Files::default()), limits, RATE);
    core.set_archive(Box::new(asked.clone()));
    core.load("beat122".into());
    let deadline = Instant::now() + Duration::from_secs(20);
    let mut block = [0.0f32; 960];
    while asked.0.lock().unwrap().len() < 2 {
        core.render(&mut block);
        std::thread::sleep(Duration::from_millis(1));
        assert!(Instant::now() < deadline);
    }
    let here = std::thread::current().id();
    assert!(!asked.0.lock().unwrap().contains(&here));
}

/// A WAV file: a tone for one second, `pause` seconds of a quiet room, a tone again.
fn talk(pause: f64) -> Vec<u8> {
    let rate = 16_000u32;
    let total = ((2.0 + pause) * f64::from(rate)) as u32;
    let mut out = Vec::new();
    out.extend(b"RIFF");
    out.extend((36 + total * 2).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend([1, 0, 1, 0]);
    out.extend(rate.to_le_bytes());
    out.extend((rate * 2).to_le_bytes());
    out.extend([2, 0, 16, 0]);
    out.extend(b"data");
    out.extend((total * 2).to_le_bytes());
    for i in 0..total {
        let t = f64::from(i) / f64::from(rate);
        let level = if (1.0..1.0 + pause).contains(&t) {
            0.003
        } else {
            0.5
        };
        let sample = level * (std::f64::consts::TAU * 300.0 * t).sin();
        out.extend(((sample * 32767.0) as i16).to_le_bytes());
    }
    out
}

struct Bytes(Vec<u8>);

impl Network for Bytes {
    fn fetch(&self, _: &str, start: u64, len: u64) -> Result<Part, FetchError> {
        let from = (start as usize).min(self.0.len());
        let to = (from + len as usize).min(self.0.len());
        Ok(Part {
            bytes: self.0[from..to].to_vec(),
            total: self.0.len() as u64,
        })
    }

    fn refresh(&self, _: &str) -> Result<String, AppError> {
        Err(AppError::new(Code::Stream, "no other URL"))
    }
}

#[test]
fn trimming_cuts_long_pauses_and_keeps_track_time() {
    let length = |trim_silence: bool, pause: f64| {
        let mut core = core(Arc::new(Bytes(talk(pause))));
        core.set_sound(&Sound {
            trim_silence,
            ..Sound::default()
        });
        core.load("talk.wav".into());
        core.play();
        let (frames, events) = render(&mut core, 60.0);
        assert!(has(&events, |e| matches!(e, Event::Ended)));
        // Where it is in the Track, not how long it took to get there.
        assert!((core.position() - (2.0 + pause)).abs() < 0.05);
        frames.len() as f64 / 2.0 / f64::from(RATE)
    };
    assert!((length(false, 3.0) - 5.0).abs() < 0.05);
    let trimmed = length(true, 3.0);
    assert!((trimmed - 2.4).abs() < 0.05, "{trimmed}");
    // The pause between two sentences is left alone.
    assert!((length(true, 0.3) - 2.3).abs() < 0.05);
}
