//! One stream on its way through the core: its bytes, its decode and the frames waiting
//! to be heard. The core holds the one playing and the one prepared to follow it.

use std::collections::VecDeque;
use std::sync::Arc;

use super::analysis::Analysis;
use super::deck::{Block, Deck};
use super::job::Job;
use super::loudness::Loudness;
use super::media::{Limits, Media, Network};
use super::stretch::Stretch;
use crate::error::AppError;

/// Quieter than this at the end of a Track is silence to leave out (-60 dB).
const SILENCE: f32 = 0.001;

/// Between words a recording is quieter than this (-40 dB), if not silent.
const PAUSE: f32 = 0.01;
/// Seconds left of a pause after the last word, and before the next.
const AFTER_WORD: f64 = 0.25;
const BEFORE_WORD: f64 = 0.15;

/// Cuts pauses short, for as long as it is asked to.
struct Trim {
    after: usize,
    before: usize,
    /// Quiet frames in a row so far.
    quiet: usize,
    /// Frames up to the next loud one that are to be heard.
    ahead: usize,
}

/// What is known about a stream, and what it is multiplied by.
pub struct Level {
    pub analysis: Option<Analysis>,
    /// Asked for once; nothing comes of a stream that cannot be read.
    pub job: Option<Job>,
    pub asked: bool,
    /// From what was decoded ahead, until the whole Track is measured.
    pub guess: Option<Option<Loudness>>,
    pub gain: f32,
    /// Nothing of it was heard yet.
    pub fresh: bool,
}

impl Default for Level {
    fn default() -> Self {
        Self {
            analysis: None,
            job: None,
            asked: false,
            guess: None,
            gain: 1.0,
            fresh: true,
        }
    }
}

/// What opening a stream needs.
#[derive(Clone)]
pub struct Source {
    pub network: Arc<dyn Network>,
    pub limits: Limits,
    /// The output's sample rate.
    pub rate: u32,
}

pub struct Stream {
    pub url: String,
    pub media: Arc<Media>,
    deck: Option<Deck>,
    /// Decoded stereo frames at the output rate, not yet taken.
    pub pending: VecDeque<f32>,
    pub decoded_all: bool,
    pub ready: bool,
    /// Times the stream was started over under another URL.
    replaced: u32,
    pub duration: Option<f64>,
    /// Of the stream itself, once its headers are read.
    pub source_rate: Option<u32>,
    /// Where this decode began, and the frames taken since.
    start: f64,
    pub taken: u64,
    /// Why no more is coming; told once what did come has played.
    pub failure: Option<AppError>,
    pub level: Level,
    /// Plays at another tempo than its own, after a beat-matched mix.
    tempo: Option<Tempo>,
    trim: Option<Trim>,
}

/// Frames taken at a time to be stretched.
const FEED: usize = 1024;

struct Tempo {
    stretch: Stretch,
    speed: f64,
    /// Where `speed` started, which sets the pace of the way back to 1.
    first: f64,
}

impl Stream {
    pub fn open(source: &Source, url: String) -> Self {
        let media = Arc::new(Media::open(
            source.network.clone(),
            url.clone(),
            source.limits,
        ));
        Self {
            url,
            deck: Some(Deck::start(media.clone(), 0.0, source.rate)),
            media,
            pending: VecDeque::new(),
            decoded_all: false,
            ready: false,
            replaced: 0,
            duration: None,
            source_rate: None,
            start: 0.0,
            taken: 0,
            failure: None,
            level: Level::default(),
            tempo: None,
            trim: None,
        }
    }

    pub fn seek(&mut self, seconds: f64, rate: u32) {
        // The old decode goes first, so it stops asking for its part of the file.
        self.deck = None;
        self.media.retry();
        self.deck = Some(Deck::start(self.media.clone(), seconds, rate));
        self.pending.clear();
        self.decoded_all = false;
        self.failure = None;
        self.tempo = None;
        self.trim = None;
        (self.start, self.taken) = (seconds, 0);
    }

    pub fn position(&self, rate: u32) -> f64 {
        let held = self
            .tempo
            .as_ref()
            .map_or(0.0, |t| t.stretch.buffered(t.speed));
        self.start + (self.taken as f64 - held) / f64::from(rate)
    }

    /// Frames from the start of the Track to the next one to be taken.
    pub fn frames_in(&self, rate: u32) -> u64 {
        (self.start * f64::from(rate)).round() as u64 + self.taken
    }

    /// Leaves out the next `frames`, which must be waiting.
    pub fn skip(&mut self, frames: usize) {
        let samples = (frames * 2).min(self.pending.len());
        self.pending.drain(..samples);
        self.taken += samples as u64 / 2;
    }

    /// From here on play at `speed` times its tempo.
    pub fn set_tempo(&mut self, speed: f64) {
        if speed != 1.0 {
            self.tempo = Some(Tempo {
                stretch: Stretch::default(),
                speed,
                first: speed,
            });
        }
    }

    /// Moves `frames` output frames of the way back to its own tempo, over `seconds`.
    pub fn ease_tempo(&mut self, frames: usize, seconds: f64, rate: u32) {
        let Some(tempo) = &mut self.tempo else {
            return;
        };
        let step = (tempo.first - 1.0).abs() * frames as f64 / (seconds * f64::from(rate));
        tempo.speed -= step.copysign(tempo.speed - 1.0);
        if (tempo.speed - 1.0) * (tempo.first - 1.0) > 1e-6 {
            return;
        }
        // There: what the stretcher holds goes back in front, to be taken as it is.
        let Some(tempo) = self.tempo.take() else {
            return;
        };
        let held = tempo.stretch.drain();
        self.taken = self.taken.saturating_sub(held.len() as u64 / 2);
        for &sample in held.iter().rev() {
            self.pending.push_front(sample);
        }
    }

    pub fn trim(&mut self, on: bool, rate: u32) {
        if on != self.trim.is_some() {
            self.trim = on.then(|| Trim {
                after: (AFTER_WORD * f64::from(rate)) as usize,
                before: (BEFORE_WORD * f64::from(rate)) as usize,
                quiet: 0,
                ahead: 0,
            });
        }
    }

    /// As `read`, leaving out the middle of long pauses. The position moves over them.
    fn read_trimmed(&mut self, out: &mut [f32], available: usize) -> usize {
        let Some(trim) = &mut self.trim else {
            return 0;
        };
        let loud = |a: f32, b: f32| a.abs().max(b.abs()) >= PAUSE;
        let (mut filled, mut left) = (0, available / 2);
        while filled + 1 < out.len() && left > 0 {
            if trim.quiet >= trim.after && trim.ahead == 0 {
                let next =
                    (0..left).position(|i| loud(self.pending[i * 2], self.pending[i * 2 + 1]));
                let cut = next.unwrap_or(left).saturating_sub(trim.before);
                self.pending.drain(..cut * 2);
                self.taken += cut as u64;
                left -= cut;
                match next {
                    Some(next) => trim.ahead = next - cut,
                    None if self.decoded_all => trim.ahead = left,
                    // More of the pause may follow; what is left is its end only then.
                    None => break,
                }
                if left == 0 {
                    break;
                }
            }
            let (Some(a), Some(b)) = (self.pending.pop_front(), self.pending.pop_front()) else {
                break;
            };
            trim.quiet = if loud(a, b) { 0 } else { trim.quiet + 1 };
            trim.ahead = trim.ahead.saturating_sub(1);
            (out[filled], out[filled + 1]) = (a, b);
            filled += 2;
            left -= 1;
            self.taken += 1;
        }
        filled
    }

    /// Moves the next samples into `out`, stretched if need be, and says how many.
    pub fn read(&mut self, out: &mut [f32], hold: usize) -> usize {
        let room = out.len() & !1;
        let mut filled = 0;
        loop {
            let available = self.available(hold);
            if self.trim.is_some() && self.tempo.is_none() {
                return self.read_trimmed(&mut out[..room], available);
            }
            let Some(tempo) = &mut self.tempo else {
                let samples = available.min(room - filled) & !1;
                for (slot, sample) in out[filled..].iter_mut().zip(self.pending.drain(..samples)) {
                    *slot = sample;
                }
                self.taken += samples as u64 / 2;
                return filled + samples;
            };
            filled += tempo.stretch.pull(&mut out[filled..room], tempo.speed);
            if filled >= room {
                return filled;
            }
            let feed = available.min(FEED * 2) & !1;
            if feed > 0 {
                let block: Vec<f32> = self.pending.drain(..feed).collect();
                tempo.stretch.push(&block);
                self.taken += feed as u64 / 2;
            } else if self.decoded_all && self.pending.is_empty() {
                tempo.stretch.finish();
                return filled + tempo.stretch.pull(&mut out[filled..room], tempo.speed);
            } else {
                return filled;
            }
        }
    }

    /// Frames waiting.
    pub fn frames(&self) -> usize {
        self.pending.len() / 2
    }

    /// Nothing is left of it.
    pub fn finished(&self) -> bool {
        let held = self
            .tempo
            .as_ref()
            .map_or(0.0, |t| t.stretch.buffered(t.speed));
        self.decoded_all && self.pending.is_empty() && held < 1.0
    }

    pub fn is_opening(&self) -> bool {
        !self.ready && self.deck.is_some()
    }

    /// Samples that may be heard now. Silence waits until it is known not to be the end
    /// of the Track, or has gone on for `hold` samples.
    pub fn available(&self, hold: usize) -> usize {
        if self.decoded_all {
            return self.pending.len();
        }
        let loud = self
            .pending
            .iter()
            .rposition(|s| s.abs() >= SILENCE)
            .map_or(0, |at| (at / 2 + 1) * 2);
        loud.max(self.pending.len().saturating_sub(hold))
    }

    /// Takes what the decoder has ready until `wanted` samples are waiting. True when
    /// the headers were read just now.
    pub fn pull(&mut self, source: &Source, wanted: usize) -> bool {
        let mut opened = false;
        while !self.decoded_all && (!self.ready || self.pending.len() < wanted) {
            let Some(block) = self.deck.as_ref().and_then(Deck::poll) else {
                break;
            };
            match block {
                Block::Ready { duration, rate } => {
                    self.source_rate = Some(rate);
                    // Again after a seek; said only once.
                    if !self.ready {
                        self.ready = true;
                        self.duration = duration;
                        opened = true;
                    }
                }
                Block::Audio(audio) => self.pending.extend(audio),
                Block::End => {
                    self.decoded_all = true;
                    self.trim_silence();
                }
                Block::Failed(error) => {
                    // Another encoding came back: open it where this one stopped.
                    if let Some(url) = self.media.replaced_by().filter(|_| self.replaced < 3) {
                        self.replaced += 1;
                        let decoded = self.start
                            + (self.taken as usize + self.frames()) as f64 / f64::from(source.rate);
                        self.media =
                            Arc::new(Media::open(source.network.clone(), url, source.limits));
                        self.deck = Some(Deck::start(self.media.clone(), decoded, source.rate));
                        continue;
                    }
                    self.deck = None;
                    self.failure = Some(error);
                }
            }
        }
        opened
    }

    fn trim_silence(&mut self) {
        let loud = self
            .pending
            .iter()
            .rposition(|s| s.abs() >= SILENCE)
            .map_or(0, |at| at / 2 + 1);
        self.pending.truncate(loud * 2);
    }
}
