//! A decode running on its own thread, so nothing that waits for the network is ever
//! in the way of commands or of sound. Two decks at once is how gapless playback and
//! crossfade will work.

use std::sync::mpsc::{sync_channel, Receiver, SyncSender, TryRecvError};
use std::sync::Arc;

use audioadapter_buffers::direct::InterleavedSlice;
use rubato::{Fft, FixedSync, Resampler};

use super::decode::Decode;
use super::media::{Cancel, Media};
use crate::error::{AppError, Code, Result};

pub enum Block {
    /// The headers were read.
    Ready {
        duration: Option<f64>,
        /// Of the stream itself.
        rate: u32,
    },
    /// Stereo interleaved, at the output rate.
    Audio(Vec<f32>),
    End,
    Failed(AppError),
}

/// Blocks decoded ahead of what the core has taken.
const QUEUE: usize = 16;

pub struct Deck {
    blocks: Receiver<Block>,
    cancel: Cancel,
}

impl Deck {
    pub fn start(media: Arc<Media>, at: f64, rate: u32) -> Self {
        let (sender, blocks) = sync_channel(QUEUE);
        let cancel = Cancel::default();
        let cancelled = cancel.clone();
        std::thread::spawn(move || {
            let end = match run(&media, &cancelled, at, rate, &sender) {
                Ok(()) => Block::End,
                Err(error) => Block::Failed(media.error().unwrap_or(error)),
            };
            if !cancelled.is_cancelled() {
                let _ = sender.send(end);
            }
        });
        Self { blocks, cancel }
    }

    pub fn poll(&self) -> Option<Block> {
        match self.blocks.try_recv() {
            Ok(block) => Some(block),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Block::Failed(AppError::new(
                Code::Internal,
                "The decoder stopped",
            ))),
        }
    }
}

impl Drop for Deck {
    fn drop(&mut self) {
        self.cancel.cancel();
    }
}

fn run(
    media: &Media,
    cancel: &Cancel,
    at: f64,
    rate: u32,
    sender: &SyncSender<Block>,
) -> Result<()> {
    let mut decode = Decode::open(media, cancel, at)?;
    let duration = decode.duration;
    if sender
        .send(Block::Ready {
            duration,
            rate: decode.rate,
        })
        .is_err()
    {
        return Ok(());
    }
    let mut resample = (decode.rate != rate)
        .then(|| Resample::new(decode.rate, rate))
        .transpose()?;
    // The newest frames are held back: the end of the file may say some are padding.
    let held = decode.rate as usize / 8 * 2;
    let mut waiting: Vec<f32> = Vec::new();
    loop {
        let block = decode.next_block()?;
        let ended = block.is_none();
        waiting.extend_from_slice(block.unwrap_or_default());
        let out = if ended {
            let padding = decode.end_padding(media, cancel) * 2;
            waiting.truncate(waiting.len().saturating_sub(padding));
            waiting.len()
        } else {
            waiting.len().saturating_sub(held)
        };
        if out > 0 {
            let audio = match &mut resample {
                Some(resample) => resample.push(&waiting[..out])?,
                None => waiting[..out].to_vec(),
            };
            waiting.drain(..out);
            if !audio.is_empty() && sender.send(Block::Audio(audio)).is_err() {
                return Ok(());
            }
        }
        if ended {
            break;
        }
    }
    if let Some(mut resample) = resample {
        let tail = resample.finish()?;
        if !tail.is_empty() {
            let _ = sender.send(Block::Audio(tail));
        }
    }
    Ok(())
}

fn internal(error: impl std::fmt::Display) -> AppError {
    AppError::new(Code::Internal, format!("Resampling: {error}"))
}

const CHUNK: usize = 1024;

/// Changes the sample rate of a stereo stream, keeping its start and length.
pub(crate) struct Resample {
    inner: Fft<f32>,
    ratio: f64,
    input: Vec<f32>,
    output: Vec<f32>,
    /// Output frames still to drop: the filter's delay.
    delay: usize,
    taken: u64,
    given: u64,
}

impl Resample {
    pub(crate) fn new(from: u32, to: u32) -> Result<Self> {
        let inner = Fft::<f32>::new(from as usize, to as usize, CHUNK, 2, FixedSync::Input)
            .map_err(internal)?;
        Ok(Self {
            delay: inner.output_delay(),
            output: vec![0.0; inner.output_frames_max() * 2],
            ratio: f64::from(to) / f64::from(from),
            inner,
            input: Vec::new(),
            taken: 0,
            given: 0,
        })
    }

    fn chunks(&mut self, out: &mut Vec<f32>) -> Result<()> {
        loop {
            let frames = self.inner.input_frames_next();
            if self.input.len() < frames * 2 {
                return Ok(());
            }
            let input =
                InterleavedSlice::new(&self.input[..frames * 2], 2, frames).map_err(internal)?;
            let capacity = self.output.len() / 2;
            let mut output =
                InterleavedSlice::new_mut(&mut self.output, 2, capacity).map_err(internal)?;
            let (read, written) = self
                .inner
                .process_into_buffer(&input, &mut output, None)
                .map_err(internal)?;
            self.input.drain(..read * 2);
            let skip = self.delay.min(written);
            self.delay -= skip;
            out.extend_from_slice(&self.output[skip * 2..written * 2]);
            self.given += (written - skip) as u64;
        }
    }

    pub(crate) fn push(&mut self, block: &[f32]) -> Result<Vec<f32>> {
        self.taken += (block.len() / 2) as u64;
        self.input.extend_from_slice(block);
        let mut out = Vec::new();
        self.chunks(&mut out)?;
        Ok(out)
    }

    /// Pushes silence through until as much has come out as went in.
    pub(crate) fn finish(&mut self) -> Result<Vec<f32>> {
        let wanted = (self.taken as f64 * self.ratio).round() as u64;
        let already = self.given;
        let mut out = Vec::new();
        while self.given < wanted {
            self.input.resize(self.inner.input_frames_next() * 2, 0.0);
            self.chunks(&mut out)?;
        }
        out.truncate((wanted.saturating_sub(already) * 2) as usize);
        Ok(out)
    }
}
