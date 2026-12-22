//! The engine without a thread or a device: commands go in, and stereo frames and
//! events come out. It holds the stream playing and the one prepared to follow it; the
//! equalizer and the visualizer feed work on what comes out.

use std::sync::Arc;

use super::eq::Equalizer;
use super::job::Job;
use super::limiter::Limiter;
use super::loudness::Meter;
use super::media::{Limits, Network};
use super::sound::Sound;
use super::stream::{Source, Stream};
use crate::error::AppError;

/// Seconds decoded ahead of what is heard, so the end of a Track is known before it
/// arrives: the silence there can be left out.
const HOLD: f64 = 10.0;
/// Seconds to move the normalization gain by 20 dB once a Track is being heard.
const GLIDE: f32 = 3.0;

#[derive(Debug, Clone)]
pub enum Event {
    LoadedMetadata,
    DurationChange,
    /// Frames are coming out again.
    Playing,
    /// Should be playing, but the next frames are not here yet.
    Waiting,
    Ended,
    Failed(AppError),
    /// The prepared stream took over.
    Advanced {
        /// Frames of the last `render` that came before it.
        at: usize,
        /// Where the one before stopped, and its length.
        from: f64,
        duration: f64,
    },
}

/// Something that reads or changes the frames on their way out, on the engine thread.
pub trait Processor: Send {
    /// Stereo interleaved.
    fn process(&mut self, frames: &mut [f32]);
    /// The next frames do not follow the last ones.
    fn reset(&mut self) {}
}

pub struct Core {
    source: Source,
    current: Option<Stream>,
    next: Option<Stream>,
    hold: f64,
    playing: bool,
    /// `Playing` was sent for the frames now coming out.
    announced: bool,
    waiting: bool,
    ended: bool,
    eq: Equalizer,
    normalize: bool,
    limiter: Limiter,
    chain: Vec<Box<dyn Processor>>,
    events: Vec<Event>,
}

/// Starts and collects the measurement of a stream.
fn measure(stream: &mut Stream, normalize: bool) {
    let level = &mut stream.level;
    if normalize && !level.asked {
        level.asked = true;
        level.job = Some(Job::start(stream.media.clone()));
    }
    if let Some(found) = level.job.as_ref().and_then(Job::poll) {
        level.job = None;
        level.measured = found;
    }
}

/// Moves frames from a stream into `out`, turned up or down as its loudness asks.
fn take(stream: &mut Stream, out: &mut [f32], hold: usize, normalize: bool, rate: u32) -> usize {
    let samples = stream.available(hold).min(out.len()) & !1;
    for (slot, sample) in out.iter_mut().zip(stream.pending.drain(..samples)) {
        *slot = sample;
    }
    if samples == 0 {
        return 0;
    }
    // Nothing of it was heard yet, so the gain can start where it belongs.
    let fresh = stream.taken == 0;
    stream.taken += samples as u64 / 2;
    let frames = &mut out[..samples];
    let level = &mut stream.level;
    let target = if !normalize {
        1.0
    } else if let Some(measured) = level.measured {
        measured.gain()
    } else {
        *level.guess.get_or_insert_with(|| {
            let mut meter = Meter::new(rate);
            meter.push(frames);
            meter.push(stream.pending.make_contiguous());
            meter.loudness().map_or(1.0, |l| l.gain())
        })
    };
    if fresh {
        level.gain = target;
    }
    if level.gain != 1.0 || target != 1.0 {
        // The same ratio every frame: an even glide in dB.
        let step = 10f32.powf(1.0 / (GLIDE * rate as f32));
        for frame in frames.chunks_exact_mut(2) {
            if level.gain < target {
                level.gain = (level.gain.max(0.001) * step).min(target);
            } else {
                level.gain = (level.gain / step).max(target);
            }
            frame[0] *= level.gain;
            frame[1] *= level.gain;
        }
    }
    samples
}

impl Core {
    pub fn new(network: Arc<dyn Network>, limits: Limits, rate: u32) -> Self {
        Self {
            source: Source {
                network,
                limits,
                rate,
            },
            current: None,
            next: None,
            hold: HOLD,
            playing: false,
            announced: false,
            waiting: false,
            ended: false,
            eq: Equalizer::new(rate),
            normalize: false,
            limiter: Limiter::new(rate),
            chain: Vec::new(),
            events: Vec::new(),
        }
    }

    pub fn add_processor(&mut self, processor: Box<dyn Processor>) {
        self.chain.push(processor);
    }

    pub fn set_sound(&mut self, sound: &Sound) {
        self.eq.set(sound.eq);
        self.normalize = sound.normalize;
    }

    /// Seconds to decode ahead.
    pub fn set_hold(&mut self, seconds: f64) {
        self.hold = seconds;
    }

    /// The loaded Track is still being measured.
    pub fn is_measuring(&self) -> bool {
        self.current.as_ref().is_some_and(|c| c.level.job.is_some())
    }

    pub fn rate(&self) -> u32 {
        self.source.rate
    }

    /// The output changed its rate: carry on from where this was.
    pub fn set_rate(&mut self, rate: u32) {
        if rate != self.source.rate {
            let position = self.position();
            self.source.rate = rate;
            self.eq.set_rate(rate);
            self.limiter = Limiter::new(rate);
            if let Some(next) = &mut self.next {
                next.seek(0.0, rate);
            }
            self.seek(position);
        }
    }

    pub fn load(&mut self, url: String) {
        self.stop();
        self.current = Some(Stream::open(&self.source, url));
    }

    /// The stream to carry on with when the loaded one ends; `None` takes it back.
    pub fn prepare(&mut self, url: Option<String>) {
        self.next = url.map(|url| Stream::open(&self.source, url));
    }

    pub fn stop(&mut self) {
        self.current = None;
        self.next = None;
        self.playing = false;
        self.restart();
    }

    fn restart(&mut self) {
        (self.announced, self.waiting, self.ended) = (false, false, false);
        self.eq.reset();
        self.limiter.reset();
        for processor in &mut self.chain {
            processor.reset();
        }
    }

    pub fn play(&mut self) {
        if self.current.is_none() {
            return;
        }
        if self.ended {
            self.seek(0.0);
        }
        self.playing = true;
        self.announced = false;
    }

    pub fn pause(&mut self) {
        self.playing = false;
    }

    pub fn seek(&mut self, seconds: f64) {
        let rate = self.source.rate;
        let Some(current) = &mut self.current else {
            return;
        };
        let end = current.duration.unwrap_or(f64::MAX);
        let seconds = if seconds.is_finite() { seconds } else { 0.0 }.clamp(0.0, end);
        current.seek(seconds, rate);
        self.restart();
    }

    pub fn position(&self) -> f64 {
        self.current
            .as_ref()
            .map_or(0.0, |c| c.position(self.source.rate))
    }

    /// Zero while unknown.
    pub fn duration(&self) -> f64 {
        self.current
            .as_ref()
            .and_then(|c| c.duration)
            .unwrap_or(0.0)
    }

    pub fn is_playing(&self) -> bool {
        self.playing
    }

    /// The headers of the loaded stream are not read yet.
    pub fn is_loading(&self) -> bool {
        self.current.as_ref().is_some_and(Stream::is_opening)
    }

    pub fn take_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }

    fn hold_samples(&self) -> usize {
        (self.hold * f64::from(self.source.rate)) as usize * 2
    }

    /// Decodes ahead and measures.
    fn feed(&mut self, wanted: usize) {
        let wanted = wanted.max(self.hold_samples());
        if let Some(current) = &mut self.current {
            if current.pull(&self.source, wanted) {
                self.events
                    .extend([Event::LoadedMetadata, Event::DurationChange]);
            }
            measure(current, self.normalize);
        }
        if let Some(next) = &mut self.next {
            next.pull(&self.source, wanted);
            measure(next, self.normalize);
            // It is loaded the usual way instead, which asks for a new URL.
            if next.failure.is_some() {
                self.next = None;
            }
        }
    }

    /// The prepared stream takes over, `at` frames into the block being filled.
    fn advance(&mut self, at: usize) -> bool {
        let Some(next) = self.next.take() else {
            return false;
        };
        let (from, duration) = (self.position(), self.duration());
        let ready = next.ready;
        self.current = Some(next);
        self.events.push(Event::Advanced { at, from, duration });
        if ready {
            self.events
                .extend([Event::LoadedMetadata, Event::DurationChange]);
        }
        true
    }

    /// Frames of the streams themselves, before anything changes the sound.
    fn mix(&mut self, out: &mut [f32]) -> usize {
        let hold = self.hold_samples();
        let mut filled = 0;
        while let Some(current) = &mut self.current {
            let room = &mut out[filled..];
            filled += take(current, room, hold, self.normalize, self.source.rate);
            // Straight on into the next one, with not a sample between.
            if filled >= out.len() & !1 || !current.finished() || !self.advance(filled / 2) {
                break;
            }
        }
        filled
    }

    /// Fills the start of `out` with the next frames and says how many there are.
    pub fn render(&mut self, out: &mut [f32]) -> usize {
        self.feed(out.len());
        // No room is not the same as nothing to play.
        if !self.playing || out.len() < 2 {
            return 0;
        }
        let samples = self.mix(out);
        let Some(current) = &mut self.current else {
            return 0;
        };
        let frames = samples / 2;
        if frames > 0 {
            let louder = self.eq.is_active() || self.normalize;
            self.eq.process(&mut out[..samples]);
            for processor in &mut self.chain {
                processor.process(&mut out[..samples]);
            }
            if louder {
                self.limiter.process(&mut out[..samples]);
            }
            if !self.announced {
                (self.announced, self.waiting) = (true, false);
                self.events.push(Event::Playing);
            }
        } else if let Some(error) = current.failure.take() {
            self.playing = false;
            self.events.push(Event::Failed(error));
        } else if current.decoded_all {
            (self.playing, self.ended) = (false, true);
            self.events.push(Event::Ended);
        } else if !self.waiting {
            (self.announced, self.waiting) = (false, true);
            self.events.push(Event::Waiting);
        }
        frames
    }
}
