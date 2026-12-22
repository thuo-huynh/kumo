//! The engine without a thread or a device: commands go in, and stereo frames and
//! events come out. It holds the stream playing and the one prepared to follow it; the
//! equalizer and the visualizer feed work on what comes out.

use std::collections::VecDeque;
use std::sync::Arc;

use super::analysis::Analysis;
use super::eq::Equalizer;
use super::job::Job;
use super::limiter::Limiter;
use super::loudness::Meter;
use super::media::{Limits, Network};
use super::sound::{Sound, Transition};
use super::stream::{Source, Stream};
use super::stretch::Stretch;
use crate::error::AppError;

/// Seconds decoded ahead of what is heard, so the end of a Track is known before it
/// arrives: the silence there can be left out.
const HOLD: f64 = 10.0;
/// Seconds to move the normalization gain by 20 dB once a Track is being heard.
const GLIDE: f32 = 3.0;
/// The longest crossfade, in seconds.
const MAX_FADE: f64 = 12.0;
/// The slowest and fastest playback.
const SPEEDS: std::ops::RangeInclusive<f64> = 0.25..=3.0;
/// Frames taken at a time to be stretched.
const FEED: usize = 1024;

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

/// The Track on its way out, still heard under the one coming in.
struct Fade {
    old: Stream,
    /// Frames in all, and mixed so far.
    length: usize,
    done: usize,
}

/// Where what is learnt about a Track is kept, by the URL it was heard from.
pub trait Archive: Send {
    fn known(&self, url: &str) -> Option<Analysis>;
    fn keep(&self, url: &str, analysis: &Analysis);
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
    transition: Transition,
    fade: Option<Fade>,
    speed: f64,
    /// Present while the speed is not 1.
    stretch: Option<Stretch>,
    /// Frames left over from stretching, played before anything else.
    leftover: VecDeque<f32>,
    hold: f64,
    playing: bool,
    /// `Playing` was sent for the frames now coming out.
    announced: bool,
    waiting: bool,
    ended: bool,
    eq: Equalizer,
    normalize: bool,
    archive: Option<Box<dyn Archive>>,
    limiter: Limiter,
    chain: Vec<Box<dyn Processor>>,
    events: Vec<Event>,
}

/// Looks up, starts and collects the analysis of a stream. With an archive every Track
/// heard is analysed, once; without one only when something needs it.
fn measure(stream: &mut Stream, needed: bool, archive: Option<&dyn Archive>) {
    let level = &mut stream.level;
    if !level.asked && (needed || archive.is_some()) {
        level.asked = true;
        level.analysis = archive.and_then(|a| a.known(&stream.url));
        if level.analysis.is_none() {
            level.job = Some(Job::start(stream.media.clone()));
        }
    }
    if let Some(found) = level.job.as_ref().and_then(Job::poll) {
        level.job = None;
        level.analysis = found;
        if let (Some(archive), Some(found)) = (archive, &found) {
            archive.keep(&stream.url, found);
        }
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
    } else if let Some(measured) = level.analysis.and_then(|a| a.loudness) {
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
            transition: Transition::default(),
            fade: None,
            speed: 1.0,
            stretch: None,
            leftover: VecDeque::new(),
            hold: HOLD,
            playing: false,
            announced: false,
            waiting: false,
            ended: false,
            eq: Equalizer::new(rate),
            normalize: false,
            archive: None,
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

    pub fn set_archive(&mut self, archive: Box<dyn Archive>) {
        self.archive = Some(archive);
    }

    /// How fast to play, the pitch staying as it is.
    pub fn set_speed(&mut self, speed: f64) {
        let speed = if speed.is_finite() { speed } else { 1.0 };
        self.speed = speed.clamp(*SPEEDS.start(), *SPEEDS.end());
        if self.speed == 1.0 {
            if let Some(stretch) = self.stretch.take() {
                self.leftover.extend(stretch.drain());
            }
        } else {
            self.stretch.get_or_insert_with(Stretch::default);
        }
    }

    pub fn speed(&self) -> f64 {
        self.speed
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
    pub fn prepare(&mut self, url: Option<String>, transition: Transition) {
        self.transition = transition;
        self.next = url.map(|url| Stream::open(&self.source, url));
    }

    pub fn stop(&mut self) {
        self.current = None;
        self.next = None;
        self.fade = None;
        self.playing = false;
        self.restart();
    }

    fn restart(&mut self) {
        self.leftover.clear();
        if self.stretch.is_some() {
            self.stretch = Some(Stretch::default());
        }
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
        self.fade = None;
        self.restart();
    }

    pub fn position(&self) -> f64 {
        let held = self
            .stretch
            .as_ref()
            .map_or(0.0, |s| s.buffered(self.speed))
            + (self.leftover.len() / 2) as f64;
        self.current.as_ref().map_or(0.0, |c| {
            (c.position(self.source.rate) - held / f64::from(self.source.rate)).max(0.0)
        })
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

    /// Frames the two Tracks are to overlap.
    fn fade_frames(&self) -> usize {
        let rate = f64::from(self.source.rate);
        let Some(next) = &self.next else {
            return 0;
        };
        // Never more than half of the one coming in.
        let half = next.duration.map_or(MAX_FADE, |d| d / 2.0);
        let seconds = self.transition.crossfade.min(half).clamp(0.0, MAX_FADE);
        (seconds * rate) as usize
    }

    /// Decodes ahead and measures.
    fn feed(&mut self, wanted: usize) {
        let fading = self.fade_frames() * 2;
        let wanted = wanted.max(self.hold_samples().max(fading) + self.source.rate as usize * 2);
        if let Some(current) = &mut self.current {
            if current.pull(&self.source, wanted) {
                self.events
                    .extend([Event::LoadedMetadata, Event::DurationChange]);
            }
            measure(current, self.normalize, self.archive.as_deref());
        }
        if let Some(next) = &mut self.next {
            next.pull(&self.source, wanted);
            measure(next, self.normalize, self.archive.as_deref());
            // It is loaded the usual way instead, which asks for a new URL.
            if next.failure.is_some() {
                self.next = None;
            }
        }
    }

    /// The prepared stream takes over, `at` frames into the block being filled. With
    /// `overlap` the one before keeps sounding for that many frames.
    fn advance(&mut self, at: usize, overlap: usize) -> bool {
        let Some(next) = self.next.take() else {
            return false;
        };
        let (from, duration) = (self.position(), self.duration());
        let ready = next.ready;
        let old = self.current.replace(next);
        self.fade = old.filter(|_| overlap > 0).map(|old| Fade {
            old,
            length: overlap,
            done: 0,
        });
        self.events.push(Event::Advanced { at, from, duration });
        if ready {
            self.events
                .extend([Event::LoadedMetadata, Event::DurationChange]);
        }
        true
    }

    /// Frames of both Tracks of a crossfade, along an equal-power curve.
    fn cross(&mut self, out: &mut [f32]) -> usize {
        let hold = self.hold_samples();
        let (Some(fade), Some(current)) = (&mut self.fade, &mut self.current) else {
            return 0;
        };
        let room = out.len().min((fade.length - fade.done) * 2);
        let coming = take(
            current,
            &mut out[..room],
            hold,
            self.normalize,
            self.source.rate,
        );
        // The one coming in sets the pace; short of it, both wait.
        let samples = if coming == 0 && current.finished() {
            room.min(fade.old.pending.len())
        } else {
            out[coming..room].fill(0.0);
            coming
        };
        let mut leaving = vec![0.0; samples];
        take(
            &mut fade.old,
            &mut leaving,
            hold,
            self.normalize,
            self.source.rate,
        );
        for (i, (frame, old)) in out[..samples]
            .chunks_exact_mut(2)
            .zip(leaving.chunks_exact(2))
            .enumerate()
        {
            if coming == 0 {
                frame.fill(0.0);
            }
            let angle = (fade.done + i) as f32 / fade.length as f32 * std::f32::consts::FRAC_PI_2;
            let (incoming, outgoing) = angle.sin_cos();
            frame[0] = frame[0] * incoming + old[0] * outgoing;
            frame[1] = frame[1] * incoming + old[1] * outgoing;
        }
        fade.done += samples / 2;
        if fade.done >= fade.length || fade.old.pending.is_empty() {
            self.fade = None;
        }
        samples
    }

    /// Frames of the streams themselves, before anything changes the sound.
    fn mix(&mut self, out: &mut [f32]) -> usize {
        let hold = self.hold_samples();
        let out_len = out.len() & !1;
        let mut filled = 0;
        while filled < out_len {
            if self.fade.is_some() {
                let mixed = self.cross(&mut out[filled..out_len]);
                filled += mixed;
                if mixed == 0 {
                    break;
                }
                continue;
            }
            let overlap = self.fade_frames() * 2;
            let next_ready = self.next.as_ref().is_some_and(|n| !n.pending.is_empty());
            let Some(current) = &mut self.current else {
                break;
            };
            let mut room = out_len - filled;
            if overlap > 0 {
                let before = current.pending.len().saturating_sub(overlap);
                if current.decoded_all && before == 0 && next_ready {
                    let rest = current.frames();
                    self.advance(filled / 2, rest);
                    continue;
                }
                // What will be faded is kept back until the end is known.
                if !current.decoded_all || next_ready {
                    room = room.min(before);
                }
            }
            let taken = take(
                current,
                &mut out[filled..filled + room],
                hold,
                self.normalize,
                self.source.rate,
            );
            filled += taken;
            // Straight on into the next one, with not a sample between.
            if current.finished() && self.advance(filled / 2, 0) {
                continue;
            }
            if taken == 0 {
                break;
            }
        }
        filled
    }

    /// `mix`, at the speed asked for.
    fn paced(&mut self, out: &mut [f32]) -> usize {
        let samples = self.leftover.len().min(out.len()) & !1;
        for (slot, sample) in out.iter_mut().zip(self.leftover.drain(..samples)) {
            *slot = sample;
        }
        if self.stretch.is_none() {
            return samples + self.mix(&mut out[samples..]);
        }
        let mut filled = samples;
        let mut block = [0.0; FEED * 2];
        while let Some(stretch) = &mut self.stretch {
            filled += stretch.pull(&mut out[filled..], self.speed);
            if filled >= out.len() & !1 {
                break;
            }
            let got = self.mix(&mut block);
            let finished = self.current.as_ref().is_some_and(Stream::finished);
            let Some(stretch) = &mut self.stretch else {
                break;
            };
            if got > 0 {
                stretch.push(&block[..got]);
            } else if finished {
                stretch.finish();
                filled += stretch.pull(&mut out[filled..], self.speed);
                break;
            } else {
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
        let samples = self.paced(out);
        let Some(current) = &mut self.current else {
            return 0;
        };
        let frames = samples / 2;
        if frames > 0 {
            let louder = self.eq.is_active() || self.normalize || self.fade.is_some();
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
