//! WASAPI exclusive mode: the device belongs to Kumo and runs at the Track's own
//! sample rate, so the Windows mixer does not resample. Behind the same `Sink` as
//! shared mode, which is what a refusal falls back to.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::Arc;

use wasapi::{
    calculate_period_100ns, initialize_mta, Device, DeviceEnumerator, Direction, SampleType,
    StreamMode, WasapiError, WaveFormat,
};
use windows::core::w;
use windows::Win32::Foundation::HANDLE;
use windows::Win32::Media::Audio::AUDCLNT_E_BUFFER_SIZE_NOT_ALIGNED;
use windows::Win32::System::Threading::{
    AvRevertMmThreadCharacteristics, AvSetMmThreadCharacteristicsW,
};

use crate::engine::encode::{encode, Encoding};
use crate::engine::gain::Gain;
use crate::engine::sink::{feed, Controls, Feed, Sink};
use crate::error::{AppError, Code, Result};

/// Tried in order: stored bits, valid bits, kind.
const FORMATS: [(usize, usize, Encoding); 4] = [
    (32, 32, Encoding::F32),
    (32, 24, Encoding::I24In32),
    (24, 24, Encoding::I24),
    (16, 16, Encoding::I16),
];
const CHANNELS: usize = 2;
/// Rates tried after the Track's own is not known yet.
const DEFAULT_RATE: u32 = 48_000;

fn refused(error: impl std::fmt::Display) -> AppError {
    AppError::new(Code::Stream, format!("Exclusive mode: {error}"))
}

pub struct ExclusiveSink {
    feed: Feed,
    rate: u32,
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
    /// The id of the device opened.
    device: String,
}

impl ExclusiveSink {
    /// The stream is made and fed on a thread of its own; this waits for its answer.
    pub fn open(device: Option<&str>, rate: Option<u32>) -> Result<Self> {
        let rate = rate.unwrap_or(DEFAULT_RATE);
        let device = device.map(str::to_string);
        let (feed, ring) = Feed::new(rate);
        let controls = feed.controls.clone();
        let stop = Arc::new(AtomicBool::new(false));
        let stopping = stop.clone();
        let (opened, answer) = channel();
        let thread = std::thread::spawn(move || {
            if let Err(e) = run(device.as_deref(), rate, ring, &controls, &stopping, &opened) {
                tracing::warn!("exclusive output: {e}");
                // Before the answer: the refusal. After it: the device was taken away.
                let _ = opened.send(Err(e));
                controls.unplugged.store(true, Ordering::Release);
                controls.broken.store(true, Ordering::Release);
            }
        });
        let device = answer.recv().map_err(refused)??;
        Ok(Self {
            feed,
            rate,
            stop,
            thread: Some(thread),
            device,
        })
    }

    pub fn device(&self) -> &str {
        &self.device
    }
}

/// The calling thread scheduled by MMCSS as audio, until dropped.
struct ProAudio(HANDLE);

impl ProAudio {
    fn join() -> Option<Self> {
        let mut task = 0;
        // SAFETY: the name is a valid string and `task` outlives the call.
        unsafe { AvSetMmThreadCharacteristicsW(w!("Pro Audio"), &mut task) }
            .inspect_err(|e| tracing::warn!("no MMCSS priority: {e}"))
            .ok()
            .map(Self)
    }
}

impl Drop for ProAudio {
    fn drop(&mut self) {
        // SAFETY: the handle came from joining on this thread.
        let _ = unsafe { AvRevertMmThreadCharacteristics(self.0) };
    }
}

fn find(id: Option<&str>) -> Result<Device> {
    let enumerator = DeviceEnumerator::new().map_err(refused)?;
    match id.and_then(|id| enumerator.get_device(id).ok()) {
        Some(device) => Ok(device),
        None => enumerator
            .get_default_device(Direction::Render)
            .map_err(refused),
    }
}

fn run(
    id: Option<&str>,
    rate: u32,
    mut ring: rtrb::Consumer<f32>,
    controls: &Controls,
    stop: &AtomicBool,
    opened: &Sender<Result<String>>,
) -> Result<()> {
    initialize_mta().ok().map_err(refused)?;
    let device = find(id)?;
    let mut client = device.get_iaudioclient().map_err(refused)?;
    let (format, encoding) = FORMATS
        .iter()
        .find_map(|&(stored, valid, encoding)| {
            let kind = if encoding == Encoding::F32 {
                SampleType::Float
            } else {
                SampleType::Int
            };
            let wanted = WaveFormat::new(stored, valid, kind, rate as usize, CHANNELS, None);
            let accepted = client.is_supported_exclusive_with_quirks(&wanted).ok()?;
            Some((accepted, encoding))
        })
        .ok_or_else(|| refused("the device takes no stereo format at this rate"))?;
    let (default_period, _) = client.get_device_period().map_err(refused)?;
    let period = client
        .calculate_aligned_period_near(default_period, Some(128), &format)
        .map_err(refused)?;
    let mode = StreamMode::EventsExclusive { period_hns: period };
    match client.initialize_client(&format, Direction::Render, mode, None) {
        Ok(()) => {}
        // The documented way back: ask again with the size the device suggests.
        Err(WasapiError::Windows(e)) if e.code() == AUDCLNT_E_BUFFER_SIZE_NOT_ALIGNED => {
            let frames = client.get_buffer_size().map_err(refused)?;
            let period = calculate_period_100ns(i64::from(frames), i64::from(rate));
            client = device.get_iaudioclient().map_err(refused)?;
            client
                .initialize_client(
                    &format,
                    Direction::Render,
                    StreamMode::EventsExclusive { period_hns: period },
                    None,
                )
                .map_err(refused)?;
        }
        Err(e) => return Err(refused(e)),
    }
    let event = client.set_get_eventhandle().map_err(refused)?;
    let render = client.get_audiorenderclient().map_err(refused)?;
    let mut gain = Gain::new(rate);
    let mut samples = Vec::new();
    let mut bytes = Vec::new();
    let mut started = false;
    let _ = opened.send(Ok(device.get_id().map_err(refused)?));
    let _priority = ProAudio::join();
    while !stop.load(Ordering::Acquire) {
        let frames = client.get_available_space_in_frames().map_err(refused)? as usize;
        samples.resize(frames * CHANNELS, 0.0f32);
        // Paused, this is silence and the ring is kept.
        feed(&mut samples, CHANNELS, &mut ring, controls, &mut gain);
        encode(&samples, encoding, &mut bytes);
        render.write_to_device(&bytes, None).map_err(refused)?;
        if !started {
            client.start_stream().map_err(refused)?;
            started = true;
        }
        event.wait_for_event(1000).map_err(refused)?;
    }
    let _ = client.stop_stream();
    Ok(())
}

impl Drop for ExclusiveSink {
    /// Returns only once the device is free again.
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Sink for ExclusiveSink {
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
    }

    /// The engine drops an exclusive output instead of stopping it.
    fn idle(&mut self) {}

    fn set_volume(&mut self, volume: f32) {
        self.feed.set_volume(volume);
    }

    fn broken(&self) -> bool {
        self.feed.controls.broken.load(Ordering::Acquire)
    }

    fn unplugged(&self) -> bool {
        self.feed.controls.unplugged.load(Ordering::Acquire)
    }

    fn exclusive(&self) -> bool {
        true
    }
}
