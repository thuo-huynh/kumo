//! The engine thread: moves frames from the core to the output and reports what the
//! listener is hearing.

use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde::Serialize;

use super::core::{Archive, Core, Event, Processor};
use super::media::{Limits, Network};
use super::sink::{Sink, Want};
use super::sound::{Sound, Transition};
use super::spectrum::Tap;
use crate::error::{Code, Result};

#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    /// `session` comes back with every report, so news about an older stream is ignored.
    Load {
        url: String,
        session: u64,
    },
    /// The stream to carry on with; its reports use `session` once it takes over.
    Prepare {
        url: Option<String>,
        session: u64,
        transition: Transition,
    },
    Play,
    Pause,
    Seek {
        seconds: f64,
        session: u64,
    },
    Volume(f32),
    Speed(f64),
    Sound(Sound),
    /// The device and mode chosen in Settings; also sent when devices come and go.
    Output {
        device: Option<String>,
        exclusive: bool,
    },
    /// Sends "spectrum" reports while on; off unless a visualizer is shown.
    Visualize(bool),
}

#[derive(Debug, Clone, Serialize)]
pub struct Report {
    pub session: u64,
    /// The `EngineEvent` names of the frontend.
    #[serde(rename = "type")]
    pub kind: &'static str,
    /// Seconds.
    pub position: f64,
    pub duration: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<Code>,
    /// Only with "spectrum": levels from 0 to 1, low bands first.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bands: Option<Vec<f32>>,
}

/// Frames rendered at once.
const BLOCK: usize = 1024;
const TICK: Duration = Duration::from_millis(10);
/// Between `timeupdate` reports, as often as an audio element sends them.
const UPDATE: Duration = Duration::from_millis(250);
/// Between `spectrum` reports: 30 a second.
const SPECTRUM: Duration = Duration::from_millis(33);
/// Paused this long, the device is stopped.
const IDLE: Duration = Duration::from_millis(500);

/// The core has moved on, but the end of the last Track is still queued.
struct Switch {
    /// Frames written from the new one.
    after: usize,
    from: f64,
    duration: f64,
}

type Open = Box<dyn FnMut(&Want) -> Result<Box<dyn Sink>>>;

struct Runtime {
    core: Core,
    open: Open,
    sink: Option<Box<dyn Sink>>,
    report: Box<dyn Fn(Report)>,
    session: u64,
    /// The session of the prepared stream.
    prepared: u64,
    switch: Option<Switch>,
    volume: f32,
    want: Want,
    /// The refusal of exclusive mode was reported.
    refused: bool,
    /// The core finished, but the last of it is still queued.
    ending: bool,
    updated: Instant,
    tap: Tap,
    drawn: Instant,
    /// The core ran dry, but what is queued still plays.
    starving: bool,
    block: Vec<f32>,
}

impl Runtime {
    fn send(&self, kind: &'static str, message: Option<String>, code: Option<Code>) {
        (self.report)(self.event(kind, message, code));
    }

    fn event(&self, kind: &'static str, message: Option<String>, code: Option<Code>) -> Report {
        Report {
            session: self.session,
            kind,
            position: self.position(),
            duration: self
                .switch
                .as_ref()
                .map_or_else(|| self.core.duration(), |s| s.duration),
            message,
            code,
            bands: None,
        }
    }

    /// Where the listener is: the core is ahead by what is queued.
    fn position(&self) -> f64 {
        let queued = self.sink.as_ref().map_or(0, |s| s.queued());
        let (end, ahead) = match &self.switch {
            Some(switch) => (switch.from, queued.saturating_sub(switch.after)),
            None => (self.core.position(), queued),
        };
        (end - ahead as f64 * self.core.speed() / f64::from(self.core.rate())).max(0.0)
    }

    /// Lets go of the output, keeping the place in the stream.
    fn close(&mut self) {
        if let Some(sink) = &self.sink {
            // All of it was heard: seeking there would lose that it ended.
            let finished = self.core.has_ended() && sink.queued() == 0;
            // What was left of the last Track goes with the output.
            self.switched();
            let heard = self.position();
            self.sink = None;
            (self.ending, self.starving) = (false, false);
            if !finished {
                self.core.seek(heard);
            }
        }
    }

    /// The output, opened again if the last one was lost.
    fn output(&mut self) -> bool {
        if self.sink.as_ref().is_some_and(|s| s.broken()) {
            self.close();
        }
        if self.sink.is_none() {
            match (self.open)(&self.want) {
                Ok(mut sink) => {
                    sink.set_volume(self.volume);
                    self.core.set_rate(sink.rate());
                    let refused = self.want.exclusive && !sink.exclusive();
                    self.sink = Some(sink);
                    if refused && !self.refused {
                        self.refused = true;
                        self.send("exclusiverefused", None, None);
                    }
                }
                Err(e) => self.send("error", Some(e.message), Some(e.code)),
            }
        }
        self.sink.is_some()
    }

    /// The listener has reached the new Track.
    fn switched(&mut self) {
        if self.switch.take().is_some() {
            self.session = self.session.max(self.prepared);
            self.send("advanced", None, None);
            if self.core.duration() > 0.0 {
                self.send("durationchange", None, None);
            }
        }
    }

    /// Opens what is now asked for and, if something was playing, carries on there.
    fn reopen(&mut self) {
        self.close();
        if self.core.is_playing() && self.output() {
            if let Some(sink) = &mut self.sink {
                sink.set_paused(false);
            }
        }
    }

    /// Exclusive mode plays at the Track's own rate. False until that is known.
    fn match_rate(&mut self) -> bool {
        if !self.want.exclusive {
            return true;
        }
        // Takes the headers without taking any frames.
        self.core.render(&mut []);
        let Some(rate) = self.core.source_rate() else {
            return false;
        };
        if self.want.rate != Some(rate) {
            self.want.rate = Some(rate);
            if self.sink.as_ref().is_some_and(|s| s.rate() != rate) {
                self.reopen();
            }
        }
        true
    }

    /// Paused long enough: the device is stopped, and given back if it was Kumo's alone.
    fn idle(&mut self) {
        if self.sink.as_ref().is_some_and(|s| s.exclusive()) {
            self.close();
        } else if let Some(sink) = &mut self.sink {
            sink.idle();
        }
    }

    fn flush(&mut self) {
        (self.ending, self.starving) = (false, false);
        if let Some(sink) = &mut self.sink {
            sink.flush();
        }
    }

    fn apply(&mut self, command: Command) {
        match command {
            Command::Load { url, session } => {
                self.session = session;
                self.switch = None;
                self.flush();
                self.core.stop();
                if self.output() {
                    self.core.load(url);
                }
            }
            Command::Play => {
                if self.output() {
                    self.core.play();
                    if let Some(sink) = &mut self.sink {
                        sink.set_paused(false);
                    }
                }
            }
            Command::Pause => {
                self.core.pause();
                if let Some(sink) = &mut self.sink {
                    sink.set_paused(true);
                }
            }
            Command::Prepare {
                url,
                session,
                transition,
            } => {
                if url.is_some() {
                    self.prepared = session;
                }
                self.core.prepare(url, transition);
            }
            Command::Seek { seconds, session } => {
                self.switched();
                self.session = session;
                self.flush();
                self.core.seek(seconds);
            }
            Command::Speed(speed) => self.core.set_speed(speed),
            Command::Sound(sound) => self.core.set_sound(&sound),
            Command::Output { device, exclusive } => {
                let changed = device != self.want.device || exclusive != self.want.exclusive;
                if changed {
                    (self.want.device, self.want.exclusive) = (device, exclusive);
                    self.core.set_native_rate(exclusive);
                    self.refused = false;
                }
                if changed || self.sink.as_ref().is_some_and(|s| s.could_move()) {
                    self.reopen();
                }
            }
            Command::Visualize(on) => self.tap.set_on(on),
            Command::Volume(volume) => {
                self.volume = volume;
                if let Some(sink) = &mut self.sink {
                    sink.set_volume(volume);
                }
            }
        }
    }

    fn pump(&mut self) {
        if self.sink.as_ref().is_some_and(|s| s.broken()) && self.core.is_playing() {
            // An unplugged device must not hand the music to the speakers.
            if self.sink.as_ref().is_some_and(|s| s.unplugged()) {
                self.core.pause();
                self.close();
                return;
            }
            if !self.output() {
                self.core.pause();
                return;
            }
            if let Some(sink) = &mut self.sink {
                sink.set_paused(false);
            }
        }
        // The next Track needs another rate: change over once the last is heard.
        if self.core.is_held()
            && self.switch.is_none()
            && self.sink.as_ref().is_some_and(|s| s.queued() == 0)
        {
            self.core.hand_over();
        }
        let ready = self.match_rate();
        let Some(mut sink) = self.sink.as_mut() else {
            return;
        };
        let mut events = Vec::new();
        loop {
            // None until the output is at the right rate.
            let frames = if ready { sink.free().min(BLOCK) } else { 0 };
            // Also while full or paused, so headers are read.
            let got = self.core.render(&mut self.block[..frames * 2]);
            let mut after = got;
            for event in self.core.take_events() {
                if let Event::Advanced { at, from, duration } = event {
                    after = got - at;
                    self.switch = Some(Switch {
                        after: 0,
                        from,
                        duration,
                    });
                } else {
                    events.push(event);
                }
            }
            if let Some(switch) = &mut self.switch {
                switch.after += after;
            }
            if got > 0 {
                sink.write(&self.block[..got * 2]);
            }
            let queued = sink.queued();
            if self.switch.as_ref().is_some_and(|s| queued <= s.after) {
                self.switched();
            }
            if got == 0 || self.sink.is_none() {
                break;
            }
            sink = self.sink.as_mut().expect("checked above");
        }
        for event in events {
            match event {
                // The new Track's own come with "advanced".
                Event::LoadedMetadata | Event::DurationChange if self.switch.is_some() => {}
                Event::LoadedMetadata => self.send("loadedmetadata", None, None),
                Event::DurationChange => self.send("durationchange", None, None),
                Event::Playing => {
                    self.starving = false;
                    self.send("playing", None, None);
                }
                Event::Waiting => self.starving = true,
                Event::Ended => self.ending = true,
                Event::Failed(e) => self.send("error", Some(e.message), Some(e.code)),
                Event::Advanced { .. } => {}
            }
        }
        // Only silence that is heard is worth a spinner.
        if self.starving && self.sink.as_ref().is_some_and(|s| s.queued() == 0) {
            self.starving = false;
            self.send("waiting", None, None);
        }
        if self.tap.is_on() && self.core.is_playing() && self.drawn.elapsed() >= SPECTRUM {
            self.drawn = Instant::now();
            let queued = self.sink.as_ref().map_or(0, |s| s.queued());
            (self.report)(Report {
                bands: Some(self.tap.bands(queued)),
                ..self.event("spectrum", None, None)
            });
        }
        if self.ending && self.sink.as_ref().is_some_and(|s| s.queued() == 0) {
            self.ending = false;
            self.send("timeupdate", None, None);
            self.send("ended", None, None);
        } else if self.core.is_playing() && self.updated.elapsed() >= UPDATE {
            self.updated = Instant::now();
            self.send("timeupdate", None, None);
        }
    }

    fn busy(&self) -> bool {
        self.core.is_playing() || self.core.is_loading() || self.ending
    }

    fn run(mut self, commands: Receiver<Command>) {
        loop {
            let command = if self.busy() {
                commands.recv_timeout(TICK)
            } else if self.sink.is_some() {
                commands.recv_timeout(IDLE)
            } else {
                commands.recv().map_err(|_| RecvTimeoutError::Disconnected)
            };
            match command {
                Ok(command) => self.apply(command),
                Err(RecvTimeoutError::Disconnected) => return,
                Err(RecvTimeoutError::Timeout) if !self.busy() => {
                    self.idle();
                    // Nothing to do until the next command.
                    match commands.recv() {
                        Ok(command) => self.apply(command),
                        Err(_) => return,
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
            }
            self.pump();
        }
    }
}

/// Starts the engine thread. It ends when the sender is dropped.
pub fn spawn(
    network: Arc<dyn Network>,
    open: impl FnMut(&Want) -> Result<Box<dyn Sink>> + Send + 'static,
    report: impl Fn(Report) + Send + 'static,
) -> Sender<Command> {
    spawn_with(network, Setup::default(), open, report)
}

/// What the app adds to the engine.
#[derive(Default)]
pub struct Setup {
    pub archive: Option<Box<dyn Archive>>,
    /// Ahead of the equalizer.
    pub correction: Vec<Box<dyn Processor>>,
    /// After the equalizer, in this order.
    pub processors: Vec<Box<dyn Processor>>,
}

/// `spawn`, with these on the way.
pub fn spawn_with(
    network: Arc<dyn Network>,
    setup: Setup,
    open: impl FnMut(&Want) -> Result<Box<dyn Sink>> + Send + 'static,
    report: impl Fn(Report) + Send + 'static,
) -> Sender<Command> {
    let (sender, commands) = channel();
    std::thread::spawn(move || {
        let mut core = Core::new(network, Limits::default(), 48_000);
        if let Some(archive) = setup.archive {
            core.set_archive(archive);
        }
        for processor in setup.correction {
            core.add_correction(processor);
        }
        for processor in setup.processors {
            core.add_processor(processor);
        }
        // Last, so it sees what is heard.
        let tap = Tap::default();
        core.add_processor(Box::new(tap.clone()));
        Runtime {
            core,
            open: Box::new(open),
            sink: None,
            report: Box::new(report),
            session: 0,
            prepared: 0,
            switch: None,
            volume: 1.0,
            want: Want::default(),
            refused: false,
            ending: false,
            updated: Instant::now(),
            tap,
            drawn: Instant::now(),
            starving: false,
            block: vec![0.0; BLOCK * 2],
        }
        .run(commands)
    });
    sender
}
