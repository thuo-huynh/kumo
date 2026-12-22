//! The engine without a thread or a device: commands go in, and stereo frames and
//! events come out. Gapless and crossfade add a second deck here; EQ, normalization and
//! the visualizer feed are `Processor`s.

use std::collections::VecDeque;
use std::sync::Arc;

use super::deck::{Block, Deck};
use super::media::{Limits, Media, Network};
use crate::error::AppError;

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
}

/// Something that reads or changes the frames on their way out, on the engine thread.
pub trait Processor: Send {
    /// Stereo interleaved.
    fn process(&mut self, frames: &mut [f32]);
    /// The next frames do not follow the last ones.
    fn reset(&mut self) {}
    /// The frames per second of what comes next.
    fn set_rate(&mut self, _rate: u32) {}
}

struct Current {
    media: Arc<Media>,
    deck: Option<Deck>,
    pending: VecDeque<f32>,
    decoded_all: bool,
    ready: bool,
    /// Times the stream was started over under another URL.
    replaced: u32,
    duration: Option<f64>,
    source_rate: Option<u32>,
}

pub struct Core {
    network: Arc<dyn Network>,
    limits: Limits,
    rate: u32,
    current: Option<Current>,
    playing: bool,
    /// `Playing` was sent for the frames now coming out.
    announced: bool,
    waiting: bool,
    ended: bool,
    start: f64,
    rendered: u64,
    chain: Vec<Box<dyn Processor>>,
    events: Vec<Event>,
}

impl Core {
    pub fn new(network: Arc<dyn Network>, limits: Limits, rate: u32) -> Self {
        Self {
            network,
            limits,
            rate,
            current: None,
            playing: false,
            announced: false,
            waiting: false,
            ended: false,
            start: 0.0,
            rendered: 0,
            chain: Vec::new(),
            events: Vec::new(),
        }
    }

    pub fn add_processor(&mut self, mut processor: Box<dyn Processor>) {
        processor.set_rate(self.rate);
        self.chain.push(processor);
    }

    pub fn rate(&self) -> u32 {
        self.rate
    }

    /// The output changed its rate: carry on from where this was.
    pub fn set_rate(&mut self, rate: u32) {
        if rate != self.rate {
            let position = self.position();
            self.rate = rate;
            for processor in &mut self.chain {
                processor.set_rate(rate);
            }
            self.seek(position);
        }
    }

    pub fn load(&mut self, url: String) {
        self.stop();
        let media = Arc::new(Media::open(self.network.clone(), url, self.limits));
        self.current = Some(Current {
            deck: Some(Deck::start(media.clone(), 0.0, self.rate)),
            media,
            pending: VecDeque::new(),
            decoded_all: false,
            ready: false,
            replaced: 0,
            duration: None,
            source_rate: None,
        });
    }

    pub fn stop(&mut self) {
        self.current = None;
        self.playing = false;
        self.restart_at(0.0);
    }

    fn restart_at(&mut self, seconds: f64) {
        self.start = seconds;
        self.rendered = 0;
        (self.announced, self.waiting, self.ended) = (false, false, false);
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
        let Some(current) = &mut self.current else {
            return;
        };
        let end = current.duration.unwrap_or(f64::MAX);
        let seconds = if seconds.is_finite() { seconds } else { 0.0 }.clamp(0.0, end);
        // The old decode goes first, so it stops asking for its part of the file.
        current.deck = None;
        current.media.retry();
        current.deck = Some(Deck::start(current.media.clone(), seconds, self.rate));
        current.pending.clear();
        current.decoded_all = false;
        self.restart_at(seconds);
    }

    pub fn position(&self) -> f64 {
        self.start + self.rendered as f64 / f64::from(self.rate)
    }

    /// Zero while unknown.
    pub fn duration(&self) -> f64 {
        self.current
            .as_ref()
            .and_then(|c| c.duration)
            .unwrap_or(0.0)
    }

    /// The stream played to its end; Play starts it over.
    pub fn has_ended(&self) -> bool {
        self.ended
    }

    pub fn is_playing(&self) -> bool {
        self.playing
    }

    /// The sample rate of the loaded stream, once its headers are read.
    pub fn source_rate(&self) -> Option<u32> {
        self.current.as_ref().and_then(|c| c.source_rate)
    }

    /// The headers of the loaded stream are not read yet.
    pub fn is_loading(&self) -> bool {
        self.current
            .as_ref()
            .is_some_and(|c| !c.ready && c.deck.is_some())
    }

    pub fn take_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }

    /// Takes what the decoder has ready until `wanted` samples are waiting.
    fn pull(&mut self, wanted: usize) {
        let Some(current) = &mut self.current else {
            return;
        };
        while !current.decoded_all && (!current.ready || current.pending.len() < wanted) {
            let Some(block) = current.deck.as_ref().and_then(Deck::poll) else {
                return;
            };
            match block {
                Block::Ready { duration, rate } => {
                    current.source_rate = Some(rate);
                    // Again after a seek; said only once.
                    if !current.ready {
                        current.ready = true;
                        current.duration = duration;
                        self.events
                            .extend([Event::LoadedMetadata, Event::DurationChange]);
                    }
                }
                Block::Audio(audio) => current.pending.extend(audio),
                Block::End => current.decoded_all = true,
                Block::Failed(error) => {
                    // Another encoding came back: open it where this one stopped.
                    if let Some(url) = current.media.replaced_by().filter(|_| current.replaced < 3)
                    {
                        current.replaced += 1;
                        let decoded = self.start
                            + (self.rendered as usize + current.pending.len() / 2) as f64
                                / f64::from(self.rate);
                        current.media =
                            Arc::new(Media::open(self.network.clone(), url, self.limits));
                        current.deck = Some(Deck::start(current.media.clone(), decoded, self.rate));
                        continue;
                    }
                    current.deck = None;
                    self.playing = false;
                    self.events.push(Event::Failed(error));
                    return;
                }
            }
        }
    }

    /// Fills the start of `out` with the next frames and says how many there are.
    pub fn render(&mut self, out: &mut [f32]) -> usize {
        self.pull(out.len());
        // No room is not the same as nothing to play.
        if !self.playing || out.len() < 2 {
            return 0;
        }
        let Some(current) = &mut self.current else {
            return 0;
        };
        let samples = current.pending.len().min(out.len()) & !1;
        for (slot, sample) in out.iter_mut().zip(current.pending.drain(..samples)) {
            *slot = sample;
        }
        let frames = samples / 2;
        if frames > 0 {
            self.rendered += frames as u64;
            for processor in &mut self.chain {
                processor.process(&mut out[..samples]);
            }
            if !self.announced {
                (self.announced, self.waiting) = (true, false);
                self.events.push(Event::Playing);
            }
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
