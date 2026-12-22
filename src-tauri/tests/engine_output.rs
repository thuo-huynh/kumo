//! The engine thread and its output: which device and mode it asks for, and what it
//! does when the device goes away.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use kumo_lib::engine::media::{FetchError, Network, Part};
use kumo_lib::engine::runtime::{self, Command, Report};
use kumo_lib::engine::sink::{Sink, Want};
use kumo_lib::engine::sound::Transition;
use kumo_lib::error::{AppError, Code};

const OPUS: &[u8] = include_bytes!("fixtures/audio/steps.webm");
const AAC: &[u8] = include_bytes!("fixtures/audio/steps.m4a");

struct Files;

impl Network for Files {
    fn fetch(&self, url: &str, start: u64, len: u64) -> Result<Part, FetchError> {
        let file = if url == "aac" { AAC } else { OPUS };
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

#[derive(Default)]
struct Outputs {
    /// Every output opened: what was asked and how many frames it took.
    opened: Vec<(Want, usize)>,
    /// Exclusive mode is refused.
    refuses: bool,
}

struct Device {
    outputs: Arc<Mutex<Outputs>>,
    unplugged: Arc<AtomicBool>,
    index: usize,
    rate: u32,
    exclusive: bool,
    queued: std::cell::Cell<usize>,
    drained: std::cell::Cell<Instant>,
}

impl Sink for Device {
    fn rate(&self) -> u32 {
        self.rate
    }
    fn free(&self) -> usize {
        // Plays at about the speed of a real device.
        let played = (self.drained.get().elapsed().as_secs_f64() * f64::from(self.rate)) as usize;
        if played > 0 {
            self.queued.set(self.queued.get().saturating_sub(played));
            self.drained.set(Instant::now());
        }
        4800 - self.queued.get()
    }
    fn queued(&self) -> usize {
        self.queued.get()
    }
    fn write(&mut self, frames: &[f32]) {
        self.queued.set(self.queued.get() + frames.len() / 2);
        self.outputs.lock().unwrap().opened[self.index].1 += frames.len() / 2;
    }
    fn flush(&mut self) {
        self.queued.set(0);
    }
    fn set_paused(&mut self, _: bool) {}
    fn idle(&mut self) {}
    fn set_volume(&mut self, _: f32) {}
    fn broken(&self) -> bool {
        self.unplugged.load(Ordering::SeqCst)
    }
    fn unplugged(&self) -> bool {
        self.broken()
    }
    fn exclusive(&self) -> bool {
        self.exclusive
    }
}

struct Engine {
    commands: Sender<Command>,
    reports: Receiver<Report>,
    outputs: Arc<Mutex<Outputs>>,
    /// The plug of the output opened last.
    plug: Arc<Mutex<Arc<AtomicBool>>>,
}

fn engine(refuses: bool) -> Engine {
    let outputs = Arc::new(Mutex::new(Outputs {
        refuses,
        ..Outputs::default()
    }));
    let plug: Arc<Mutex<Arc<AtomicBool>>> = Default::default();
    let (report, reports) = channel();
    let (all, last) = (outputs.clone(), plug.clone());
    let commands = runtime::spawn(
        Arc::new(Files),
        move |want: &Want| {
            let unplugged = Arc::new(AtomicBool::new(false));
            *last.lock().unwrap() = unplugged.clone();
            let mut outputs = all.lock().unwrap();
            let exclusive = want.exclusive && !outputs.refuses;
            outputs.opened.push((want.clone(), 0));
            Ok(Box::new(Device {
                outputs: all.clone(),
                unplugged,
                index: outputs.opened.len() - 1,
                rate: want.rate.filter(|_| exclusive).unwrap_or(48_000),
                exclusive,
                queued: Default::default(),
                drained: Instant::now().into(),
            }) as Box<dyn Sink>)
        },
        move |r: Report| {
            let _ = report.send(r);
        },
    );
    Engine {
        commands,
        reports,
        outputs,
        plug,
    }
}

impl Engine {
    fn send(&self, command: Command) {
        self.commands.send(command).unwrap();
    }

    fn play(&self, url: &str) {
        self.send(Command::Load {
            url: url.into(),
            session: 1,
        });
        self.send(Command::Play);
    }

    fn until(&self, kind: &str) -> Report {
        loop {
            let report = self.reports.recv_timeout(Duration::from_secs(10)).unwrap();
            if report.kind == kind {
                return report;
            }
        }
    }

    fn drain(&self) -> Vec<Report> {
        std::thread::sleep(Duration::from_millis(300));
        self.reports.try_iter().collect()
    }
}

#[test]
fn another_device_takes_over_where_the_last_one_was() {
    let engine = engine(false);
    engine.play("opus");
    let before = engine.until("timeupdate");
    engine.send(Command::Output {
        device: Some("usb".into()),
        exclusive: false,
    });
    let report = engine.until("playing");
    assert!(report.position >= before.position - 0.25);
    let outputs = engine.outputs.lock().unwrap();
    assert_eq!(outputs.opened.len(), 2);
    assert_eq!(outputs.opened[1].0.device.as_deref(), Some("usb"));
    assert!(outputs.opened[1].1 > 0);
}

#[test]
fn an_unplugged_device_does_not_hand_the_music_to_another() {
    let engine = engine(false);
    engine.play("opus");
    engine.until("timeupdate");
    engine.plug.lock().unwrap().store(true, Ordering::SeqCst);
    engine.drain();
    assert!(engine.drain().iter().all(|r| r.kind != "timeupdate"));
    assert_eq!(engine.outputs.lock().unwrap().opened.len(), 1);
    // Asked to, it plays on what is there.
    engine.send(Command::Play);
    engine.until("timeupdate");
    assert_eq!(engine.outputs.lock().unwrap().opened.len(), 2);
}

#[test]
fn exclusive_mode_asks_for_the_tracks_own_rate() {
    let engine = engine(false);
    engine.send(Command::Output {
        device: None,
        exclusive: true,
    });
    engine.play("aac");
    engine.until("timeupdate");
    let outputs = engine.outputs.lock().unwrap();
    let (want, frames) = outputs.opened.last().unwrap();
    assert!(want.exclusive);
    assert_eq!(want.rate, Some(44_100));
    assert!(*frames > 0);
    // Nothing went out at the mixer's rate first.
    assert!(outputs.opened.iter().rev().skip(1).all(|o| o.1 == 0));
}

#[test]
fn the_spectrum_is_sent_only_while_asked_and_playing() {
    let engine = engine(false);
    engine.play("opus");
    engine.until("timeupdate");
    assert!(engine.drain().iter().all(|r| r.kind != "spectrum"));
    engine.send(Command::Visualize(true));
    let bands = engine.until("spectrum").bands.unwrap();
    assert_eq!(bands.len(), 48);
    assert!(bands.iter().all(|b| (0.0..=1.0).contains(b)));
    engine.send(Command::Pause);
    engine.drain();
    assert!(engine.drain().iter().all(|r| r.kind != "spectrum"));
    engine.send(Command::Play);
    engine.until("spectrum");
    engine.send(Command::Visualize(false));
    engine.drain();
    assert!(engine.drain().iter().all(|r| r.kind != "spectrum"));
}

#[test]
fn giving_an_exclusive_device_back_after_the_end_still_replays_from_the_start() {
    let engine = engine(false);
    engine.send(Command::Output {
        device: None,
        exclusive: true,
    });
    engine.play("opus");
    engine.until("playing");
    engine.send(Command::Seek {
        seconds: 11.5,
        session: 1,
    });
    engine.until("ended");
    // Long enough paused for the device to be let go.
    engine.send(Command::Pause);
    std::thread::sleep(Duration::from_millis(900));
    engine.drain();
    engine.send(Command::Play);
    assert!(engine.until("timeupdate").position < 6.0);
}

#[test]
fn a_refused_exclusive_mode_plays_shared_and_says_so_once() {
    let engine = engine(true);
    engine.send(Command::Output {
        device: None,
        exclusive: true,
    });
    engine.play("aac");
    let mut kinds = vec![engine.until("exclusiverefused").kind];
    engine.until("timeupdate");
    engine.play("opus");
    engine.until("timeupdate");
    kinds.extend(engine.drain().iter().map(|r| r.kind));
    assert_eq!(
        kinds.iter().filter(|k| **k == "exclusiverefused").count(),
        1
    );
}

#[test]
fn exclusive_mode_reopens_between_tracks_of_different_rates_without_losing_either() {
    let engine = engine(false);
    engine.send(Command::Output {
        device: None,
        exclusive: true,
    });
    engine.play("aac");
    engine.send(Command::Prepare {
        url: Some("opus".into()),
        session: 2,
        transition: Transition {
            crossfade: 5.0,
            auto_mix: false,
        },
    });
    engine.until("playing");
    engine.send(Command::Seek {
        seconds: 10.0,
        session: 1,
    });
    let advanced = engine.until("advanced");
    assert_eq!(advanced.session, 2);
    let update = engine.until("timeupdate");
    assert!(update.position < 1.0, "{}", update.position);
    let outputs = engine.outputs.lock().unwrap();
    let (first, last) = (
        &outputs.opened[outputs.opened.len() - 2],
        outputs.opened.last().unwrap(),
    );
    assert_eq!(first.0.rate, Some(44_100));
    assert_eq!(last.0.rate, Some(48_000));
    // The end of the first was heard at its own rate, none of it under the second's.
    assert!(first.1 >= 80_000, "{}", first.1);
}

#[test]
fn exclusive_mode_stays_gapless_between_tracks_of_one_rate() {
    let engine = engine(false);
    engine.send(Command::Output {
        device: None,
        exclusive: true,
    });
    engine.play("opus");
    engine.send(Command::Prepare {
        url: Some("opus".into()),
        session: 2,
        transition: Transition::default(),
    });
    engine.until("playing");
    let outputs = engine.outputs.lock().unwrap().opened.len();
    engine.send(Command::Seek {
        seconds: 10.5,
        session: 1,
    });
    assert_eq!(engine.until("advanced").session, 2);
    engine.until("timeupdate");
    assert_eq!(engine.outputs.lock().unwrap().opened.len(), outputs);
}
