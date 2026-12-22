//! One stream on its way through the core: its bytes, its decode and the frames waiting
//! to be heard. The core holds the one playing and the one prepared to follow it.

use std::collections::VecDeque;
use std::sync::Arc;

use super::analysis::Analysis;
use super::deck::{Block, Deck};
use super::job::Job;
use super::media::{Limits, Media, Network};
use crate::error::AppError;

/// Quieter than this at the end of a Track is silence to leave out (-60 dB).
const SILENCE: f32 = 0.001;

/// What is known about a stream, and what it is multiplied by.
pub struct Level {
    pub analysis: Option<Analysis>,
    /// Asked for once; nothing comes of a stream that cannot be read.
    pub job: Option<Job>,
    pub asked: bool,
    /// From what was decoded ahead, until the whole Track is measured.
    pub guess: Option<f32>,
    pub gain: f32,
}

impl Default for Level {
    fn default() -> Self {
        Self {
            analysis: None,
            job: None,
            asked: false,
            guess: None,
            gain: 1.0,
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
    /// Where this decode began, and the frames taken since.
    start: f64,
    pub taken: u64,
    /// Why no more is coming; told once what did come has played.
    pub failure: Option<AppError>,
    pub level: Level,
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
            start: 0.0,
            taken: 0,
            failure: None,
            level: Level::default(),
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
        (self.start, self.taken) = (seconds, 0);
    }

    pub fn position(&self, rate: u32) -> f64 {
        self.start + self.taken as f64 / f64::from(rate)
    }

    /// Frames waiting.
    pub fn frames(&self) -> usize {
        self.pending.len() / 2
    }

    /// Nothing is left of it.
    pub fn finished(&self) -> bool {
        self.decoded_all && self.pending.is_empty()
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
                Block::Ready { duration } => {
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
