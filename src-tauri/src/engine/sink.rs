//! The way out to the speakers: cpal, which is WASAPI shared mode on Windows. The audio
//! callback only reads a lock-free ring and atomics; it never waits.
//!
//! Choosing a device, and WASAPI exclusive mode, go behind `Sink`.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{ErrorKind, FromSample, SampleFormat, SizedSample, StreamConfig};

use super::gain::Gain;
use crate::error::{AppError, Code, Result};

/// Seconds of audio waiting between the engine and the device.
const BUFFERED: f64 = 0.2;

/// What the engine thread needs from an output; in memory in tests.
pub trait Sink {
    fn rate(&self) -> u32;
    /// Frames that can be written now.
    fn free(&self) -> usize;
    /// Frames written but not yet played.
    fn queued(&self) -> usize;
    /// Stereo interleaved, no more than `free`.
    fn write(&mut self, frames: &[f32]);
    /// Drops everything queued.
    fn flush(&mut self);
    fn set_paused(&mut self, paused: bool);
    /// Stops the device while nothing plays.
    fn idle(&mut self);
    /// 0 to 1.
    fn set_volume(&mut self, volume: f32);
    /// The device is gone; open another one.
    fn broken(&self) -> bool;
}

struct Controls {
    volume: AtomicU32,
    paused: AtomicBool,
    flush_asked: AtomicU32,
    flush_done: AtomicU32,
    broken: AtomicBool,
}

impl Default for Controls {
    fn default() -> Self {
        Self {
            volume: AtomicU32::new(1.0f32.to_bits()),
            paused: AtomicBool::new(false),
            flush_asked: AtomicU32::new(0),
            flush_done: AtomicU32::new(0),
            broken: AtomicBool::new(false),
        }
    }
}

/// The audio callback: no allocation, no lock, no waiting.
fn feed<T: SizedSample + FromSample<f32>>(
    out: &mut [T],
    channels: usize,
    ring: &mut rtrb::Consumer<f32>,
    controls: &Controls,
    gain: &mut Gain,
) {
    let asked = controls.flush_asked.load(Ordering::Acquire);
    if controls.flush_done.load(Ordering::Relaxed) != asked {
        while ring.pop().is_ok() {}
        gain.restart();
        controls.flush_done.store(asked, Ordering::Release);
    }
    let paused = controls.paused.load(Ordering::Relaxed);
    let target = if paused {
        0.0
    } else {
        f32::from_bits(controls.volume.load(Ordering::Relaxed))
    };
    for frame in out.chunks_mut(channels) {
        // Paused and faded out: what is queued stays for later.
        let (left, right) = if (paused && gain.is_silent()) || ring.slots() < 2 {
            (0.0, 0.0)
        } else {
            let level = gain.next(target);
            let left = ring.pop().unwrap_or(0.0);
            let right = ring.pop().unwrap_or(0.0);
            (left * level, right * level)
        };
        match frame {
            [mono] => *mono = T::from_sample((left + right) / 2.0),
            [first, second, rest @ ..] => {
                *first = T::from_sample(left);
                *second = T::from_sample(right);
                for other in rest {
                    *other = T::from_sample(0.0);
                }
            }
            [] => {}
        }
    }
}

pub struct CpalSink {
    stream: cpal::Stream,
    ring: rtrb::Producer<f32>,
    controls: Arc<Controls>,
    rate: u32,
    running: bool,
}

fn unavailable(error: impl std::fmt::Display) -> AppError {
    AppError::new(Code::Stream, format!("No audio output: {error}"))
}

fn build<T: SizedSample + FromSample<f32>>(
    device: &cpal::Device,
    config: StreamConfig,
    mut ring: rtrb::Consumer<f32>,
    controls: Arc<Controls>,
) -> Result<cpal::Stream> {
    let channels = usize::from(config.channels);
    let mut gain = Gain::new(config.sample_rate);
    let failed = controls.clone();
    device
        .build_output_stream(
            config,
            move |out: &mut [T], _: &cpal::OutputCallbackInfo| {
                feed(out, channels, &mut ring, &controls, &mut gain)
            },
            move |error| {
                // The others are notices; the stream carries on.
                if matches!(
                    error.kind(),
                    ErrorKind::DeviceNotAvailable | ErrorKind::StreamInvalidated
                ) {
                    failed.broken.store(true, Ordering::Release);
                }
            },
            None,
        )
        .map_err(unavailable)
}

impl CpalSink {
    /// The device Windows uses by default.
    pub fn open() -> Result<Self> {
        let device = cpal::default_host()
            .default_output_device()
            .ok_or_else(|| unavailable("no device"))?;
        let supported = device.default_output_config().map_err(unavailable)?;
        let config = supported.config();
        let rate = config.sample_rate;
        let (ring, consumer) = rtrb::RingBuffer::new((f64::from(rate) * BUFFERED) as usize * 2);
        let controls = Arc::new(Controls::default());
        let shared = controls.clone();
        let stream = match supported.sample_format() {
            SampleFormat::F32 => build::<f32>(&device, config, consumer, shared),
            SampleFormat::I16 => build::<i16>(&device, config, consumer, shared),
            SampleFormat::I32 => build::<i32>(&device, config, consumer, shared),
            SampleFormat::U16 => build::<u16>(&device, config, consumer, shared),
            other => Err(unavailable(format!("unsupported format {other}"))),
        }?;
        Ok(Self {
            stream,
            ring,
            controls,
            rate,
            running: false,
        })
    }

    fn flushing(&self) -> bool {
        self.controls.flush_asked.load(Ordering::Acquire)
            != self.controls.flush_done.load(Ordering::Acquire)
    }
}

impl Sink for CpalSink {
    fn rate(&self) -> u32 {
        self.rate
    }

    fn free(&self) -> usize {
        if self.flushing() {
            0
        } else {
            self.ring.slots() / 2
        }
    }

    fn queued(&self) -> usize {
        if self.flushing() {
            0
        } else {
            (self.ring.buffer().capacity() - self.ring.slots()) / 2
        }
    }

    fn write(&mut self, frames: &[f32]) {
        for &sample in frames {
            if self.ring.push(sample).is_err() {
                break;
            }
        }
    }

    fn flush(&mut self) {
        self.controls.flush_asked.fetch_add(1, Ordering::AcqRel);
    }

    fn set_paused(&mut self, paused: bool) {
        self.controls.paused.store(paused, Ordering::Relaxed);
        if !paused && !self.running {
            match self.stream.play() {
                Ok(()) => self.running = true,
                Err(e) => {
                    tracing::warn!("audio output: {e}");
                    self.controls.broken.store(true, Ordering::Release);
                }
            }
        }
    }

    fn idle(&mut self) {
        if self.running && self.stream.pause().is_ok() {
            self.running = false;
        }
    }

    fn set_volume(&mut self, volume: f32) {
        self.controls
            .volume
            .store(volume.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
    }

    fn broken(&self) -> bool {
        self.controls.broken.load(Ordering::Acquire)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(
        ring: &mut rtrb::Consumer<f32>,
        controls: &Controls,
        gain: &mut Gain,
        frames: usize,
    ) -> Vec<f32> {
        let mut out = vec![9.0f32; frames * 2];
        feed(&mut out, 2, ring, controls, gain);
        out
    }

    #[test]
    fn the_callback_fades_keeps_the_queue_while_paused_and_flushes() {
        let (mut producer, mut ring) = rtrb::RingBuffer::new(4000);
        for _ in 0..4000 {
            producer.push(0.5).unwrap();
        }
        let controls = Controls::default();
        // 10 ms at 10 kHz: 100 frames from silence to full.
        let mut gain = Gain::new(10_000);

        let out = run(&mut ring, &controls, &mut gain, 200);
        assert!(out[0] < 0.01 && (out[399] - 0.5).abs() < 1e-6);
        assert!(out.windows(2).all(|w| (w[1] - w[0]).abs() < 0.01));

        controls.paused.store(true, Ordering::Relaxed);
        let out = run(&mut ring, &controls, &mut gain, 200);
        assert!(out.windows(2).all(|w| (w[1] - w[0]).abs() < 0.01));
        assert_eq!(out[399], 0.0);
        let kept = ring.slots();
        run(&mut ring, &controls, &mut gain, 200);
        assert_eq!(ring.slots(), kept);

        controls.flush_asked.store(1, Ordering::Release);
        run(&mut ring, &controls, &mut gain, 10);
        assert_eq!(ring.slots(), 0);
        assert_eq!(controls.flush_done.load(Ordering::Acquire), 1);
    }
}
