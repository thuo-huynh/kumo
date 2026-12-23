//! The way out to the speakers: cpal, which is WASAPI shared mode on Windows. The audio
//! callback only reads a lock-free ring and atomics; it never waits.
//!
//! A chosen device and WASAPI exclusive mode (`win/exclusive.rs`) are asked for with
//! `Want`.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{ErrorKind, FromSample, SampleFormat, SizedSample, StreamConfig};

use super::gain::Gain;
use crate::error::{AppError, Code, Result};
use crate::output::OutputDevice;

/// Seconds of audio waiting between the engine and the device.
pub(crate) const BUFFERED: f64 = 0.2;

/// The output the engine asks for.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Want {
    /// `None` follows the system's default.
    pub device: Option<String>,
    pub exclusive: bool,
    /// The Track's sample rate, asked for in exclusive mode.
    pub rate: Option<u32>,
}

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
    /// Broken because the device was unplugged: nothing else should start by itself.
    fn unplugged(&self) -> bool {
        false
    }
    /// The device asked for was not there before and is now.
    fn could_move(&self) -> bool {
        false
    }
    /// The device is held for Kumo alone.
    fn exclusive(&self) -> bool {
        false
    }
}

pub(crate) struct Controls {
    pub(crate) volume: AtomicU32,
    pub(crate) paused: AtomicBool,
    pub(crate) flush_asked: AtomicU32,
    pub(crate) flush_done: AtomicU32,
    pub(crate) broken: AtomicBool,
    pub(crate) unplugged: AtomicBool,
}

impl Default for Controls {
    fn default() -> Self {
        Self {
            volume: AtomicU32::new(1.0f32.to_bits()),
            paused: AtomicBool::new(false),
            flush_asked: AtomicU32::new(0),
            flush_done: AtomicU32::new(0),
            broken: AtomicBool::new(false),
            unplugged: AtomicBool::new(false),
        }
    }
}

/// The audio callback: no allocation, no lock, no waiting.
pub(crate) fn feed<T: SizedSample + FromSample<f32>>(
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

/// The engine's end of the ring, the same whichever backend drains it.
pub(crate) struct Feed {
    ring: rtrb::Producer<f32>,
    pub(crate) controls: Arc<Controls>,
}

impl Feed {
    pub(crate) fn new(rate: u32) -> (Self, rtrb::Consumer<f32>) {
        let (ring, consumer) = rtrb::RingBuffer::new((f64::from(rate) * BUFFERED) as usize * 2);
        let controls = Arc::new(Controls::default());
        (Self { ring, controls }, consumer)
    }

    fn flushing(&self) -> bool {
        self.controls.flush_asked.load(Ordering::Acquire)
            != self.controls.flush_done.load(Ordering::Acquire)
    }

    pub(crate) fn free(&self) -> usize {
        if self.flushing() {
            0
        } else {
            self.ring.slots() / 2
        }
    }

    pub(crate) fn queued(&self) -> usize {
        if self.flushing() {
            0
        } else {
            (self.ring.buffer().capacity() - self.ring.slots()) / 2
        }
    }

    pub(crate) fn write(&mut self, frames: &[f32]) {
        for &sample in frames {
            if self.ring.push(sample).is_err() {
                break;
            }
        }
    }

    pub(crate) fn flush(&self) {
        self.controls.flush_asked.fetch_add(1, Ordering::AcqRel);
    }

    pub(crate) fn set_volume(&self, volume: f32) {
        self.controls
            .volume
            .store(volume.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
    }
}

pub struct CpalSink {
    stream: cpal::Stream,
    feed: Feed,
    rate: u32,
    running: bool,
    /// The id of the device opened.
    device: String,
    /// The one asked for, when it was not there.
    missing: Option<String>,
    /// Bound to one device where the system's default was meant to be followed.
    bound: bool,
}

fn device_id(device: &cpal::Device) -> Option<String> {
    device.id().ok().map(|id| id.id().to_string())
}

fn device_named(id: &str) -> Option<cpal::Device> {
    cpal::default_host()
        .output_devices()
        .ok()?
        .find(|d| device_id(d).as_deref() == Some(id))
}

/// The outputs that can be chosen now.
pub fn devices() -> Result<Vec<OutputDevice>> {
    Ok(cpal::default_host()
        .output_devices()
        .map_err(unavailable)?
        .filter_map(|device| {
            Some(OutputDevice {
                id: device_id(&device)?,
                name: device.description().ok()?.name().to_string(),
            })
        })
        .collect())
}

/// The id of the system's default output.
pub fn default_device() -> Option<String> {
    device_id(&cpal::default_host().default_output_device()?)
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
            // The others are notices; the stream carries on.
            move |error| match error.kind() {
                ErrorKind::DeviceNotAvailable => {
                    failed.unplugged.store(true, Ordering::Release);
                    failed.broken.store(true, Ordering::Release);
                }
                ErrorKind::StreamInvalidated => failed.broken.store(true, Ordering::Release),
                _ => {}
            },
            None,
        )
        .map_err(unavailable)
}

impl CpalSink {
    /// The device asked for, or the system's default when it is not there.
    pub fn open(wanted: Option<&str>) -> Result<Self> {
        let chosen = wanted.and_then(device_named);
        let missing = wanted.filter(|_| chosen.is_none()).map(str::to_string);
        if let Some(device) = &chosen {
            return Self::open_on(device, None, false);
        }
        let default = cpal::default_host()
            .default_output_device()
            .ok_or_else(|| unavailable("no device"))?;
        Self::open_on(&default, missing.clone(), false).or_else(|error| {
            // Windows at times refuses its "whatever is the default" device for as long as
            // the app runs (RPC_E_CHANGED_MODE), while the device behind it still opens.
            tracing::warn!("the default output, opening the device itself: {error}");
            let device = default_device().and_then(|id| device_named(&id));
            Self::open_on(&device.ok_or(error)?, missing, true)
        })
    }

    fn open_on(device: &cpal::Device, missing: Option<String>, bound: bool) -> Result<Self> {
        let supported = device.default_output_config().map_err(unavailable)?;
        let config = supported.config();
        let rate = config.sample_rate;
        let (feed, consumer) = Feed::new(rate);
        let shared = feed.controls.clone();
        let stream = match supported.sample_format() {
            SampleFormat::F32 => build::<f32>(device, config, consumer, shared),
            SampleFormat::I16 => build::<i16>(device, config, consumer, shared),
            SampleFormat::I32 => build::<i32>(device, config, consumer, shared),
            SampleFormat::U16 => build::<u16>(device, config, consumer, shared),
            other => Err(unavailable(format!("unsupported format {other}"))),
        }?;
        Ok(Self {
            stream,
            feed,
            rate,
            running: false,
            device: device_id(device).unwrap_or_default(),
            missing,
            bound,
        })
    }

    pub fn device(&self) -> &str {
        &self.device
    }
}

impl Sink for CpalSink {
    fn rate(&self) -> u32 {
        self.rate
    }

    fn free(&self) -> usize {
        self.feed.free()
    }

    fn queued(&self) -> usize {
        self.feed.queued()
    }

    fn write(&mut self, frames: &[f32]) {
        self.feed.write(frames);
    }

    fn flush(&mut self) {
        self.feed.flush();
    }

    fn set_paused(&mut self, paused: bool) {
        self.feed.controls.paused.store(paused, Ordering::Relaxed);
        if !paused && !self.running {
            match self.stream.play() {
                Ok(()) => self.running = true,
                Err(e) => {
                    tracing::warn!("audio output: {e}");
                    self.feed.controls.broken.store(true, Ordering::Release);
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
        self.feed.set_volume(volume);
    }

    fn broken(&self) -> bool {
        self.feed.controls.broken.load(Ordering::Acquire)
    }

    fn unplugged(&self) -> bool {
        self.feed.controls.unplugged.load(Ordering::Acquire)
    }

    fn could_move(&self) -> bool {
        self.missing
            .as_deref()
            .is_some_and(|id| device_named(id).is_some())
            || self.bound && default_device().is_some_and(|id| id != self.device)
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
