//! Names the song that is playing nearby or on this computer. Sound is recorded only
//! between `recognize_start` and its answer, stays in memory, and never leaves: only its
//! fingerprint is sent. See ADR 0022.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use async_trait::async_trait;
use base64::prelude::{Engine as _, BASE64_STANDARD};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, Sample, SampleFormat, SizedSample, StreamConfig};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tauri::{AppHandle, Manager, State};
use tokio::sync::watch;

use crate::engine::deck::Resample;
use crate::error::{AppError, Code, Result};
use crate::fingerprint::{fingerprint, Fingerprint, RATE};
use crate::AppState;

/// Asked after each of these many seconds, until there is an answer.
const ASK_AT: [u64; 3] = [4, 8, 12];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    Microphone,
    /// What this computer is playing. Windows only.
    Computer,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Song {
    pub title: String,
    pub artist: String,
}

#[async_trait]
pub trait Recognizer: Send + Sync {
    async fn ask(&self, print: &Fingerprint) -> Result<Option<Song>>;
}

/// Shazam's servers, spoken to without an agreement: they can change or refuse at any time.
pub struct Shazam(pub reqwest::Client);

/// A random name for one question, so that two cannot be tied together.
fn tag() -> Result<String> {
    use ring::rand::SecureRandom;
    let mut bytes = [0u8; 16];
    ring::rand::SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| AppError::new(Code::Internal, "No random numbers"))?;
    let hex: String = bytes.iter().map(|b| format!("{b:02X}")).collect();
    Ok(format!(
        "{}-{}-{}-{}-{}",
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..]
    ))
}

fn song(answer: &Value) -> Option<Song> {
    let text = |key: &str| {
        answer["track"][key]
            .as_str()
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .map(str::to_string)
    };
    Some(Song {
        title: text("title")?,
        artist: text("subtitle").unwrap_or_default(),
    })
}

#[async_trait]
impl Recognizer for Shazam {
    async fn ask(&self, print: &Fingerprint) -> Result<Option<Song>> {
        let network = |e: reqwest::Error| AppError::new(Code::Network, e.to_string());
        let url = format!(
            "https://amp.shazam.com/discovery/v5/en/US/android/-/tag/{}/{}?sync=true&webv3=true&sampling=true&connected=&shazamapiversion=v3&sharehub=true&video=v3",
            tag()?,
            tag()?
        );
        let now = chrono::Utc::now().timestamp_millis();
        let uri = format!(
            "data:audio/vnd.shazam.sig;base64,{}",
            BASE64_STANDARD.encode(print.encode())
        );
        let answer: Value = self
            .0
            .post(url)
            .header("User-Agent", concat!("Kumo/", env!("CARGO_PKG_VERSION")))
            .header("Content-Language", "en_US")
            .timeout(Duration::from_secs(15))
            // Where the user is stays with them.
            .json(&json!({
                "geolocation": { "altitude": 0, "latitude": 0, "longitude": 0 },
                "signature": { "samplems": print.millis(), "timestamp": now, "uri": uri },
                "timestamp": now,
                "timezone": "UTC",
            }))
            .send()
            .await
            .map_err(network)?
            .error_for_status()
            .map_err(network)?
            .json()
            .await
            .map_err(|e| AppError::new(Code::Parse, e.to_string()))?;
        Ok(song(&answer))
    }
}

/// Mono samples as they come in.
#[derive(Default)]
struct Heard {
    samples: Vec<f32>,
    rate: u32,
    failed: Option<String>,
}

type Shared = Arc<Mutex<Heard>>;

fn lock(heard: &Shared) -> MutexGuard<'_, Heard> {
    heard.lock().unwrap_or_else(PoisonError::into_inner)
}

fn no_input(error: impl std::fmt::Display) -> AppError {
    AppError::new(Code::Stream, format!("Cannot listen: {error}"))
}

fn build<T: SizedSample>(
    device: &cpal::Device,
    config: StreamConfig,
    heard: Shared,
) -> Result<cpal::Stream>
where
    f32: FromSample<T>,
{
    let channels = usize::from(config.channels).max(1);
    let failed = heard.clone();
    device
        .build_input_stream(
            config,
            move |data: &[T], _: &cpal::InputCallbackInfo| {
                let mono = data.chunks_exact(channels).map(|frame| {
                    frame.iter().map(|&s| f32::from_sample(s)).sum::<f32>() / channels as f32
                });
                lock(&heard).samples.extend(mono);
            },
            move |error| {
                if error.kind() == cpal::ErrorKind::DeviceNotAvailable {
                    lock(&failed).failed = Some(error.to_string());
                }
            },
            None,
        )
        .map_err(no_input)
}

fn open(source: Source, heard: &Shared) -> Result<cpal::Stream> {
    let host = cpal::default_host();
    // On Windows, recording from an output hears what it plays.
    let (device, config) = match source {
        Source::Microphone => {
            let device = host.default_input_device();
            let device = device.ok_or_else(|| no_input("no microphone"))?;
            let config = device.default_input_config().map_err(no_input)?;
            (device, config)
        }
        Source::Computer if cfg!(windows) => {
            let device = host.default_output_device();
            let device = device.ok_or_else(|| no_input("no output"))?;
            let config = device.default_output_config().map_err(no_input)?;
            (device, config)
        }
        Source::Computer => return Err(no_input("only Windows can record its own sound")),
    };
    let format = config.sample_format();
    let config = config.config();
    lock(heard).rate = config.sample_rate;
    let stream = match format {
        SampleFormat::F32 => build::<f32>(&device, config, heard.clone()),
        SampleFormat::I16 => build::<i16>(&device, config, heard.clone()),
        SampleFormat::I32 => build::<i32>(&device, config, heard.clone()),
        SampleFormat::U16 => build::<u16>(&device, config, heard.clone()),
        other => Err(no_input(format!("unsupported format {other}"))),
    }?;
    stream.play().map_err(no_input)?;
    Ok(stream)
}

/// Records until dropped. The stream lives on its own thread, as it cannot move between them.
struct Recording {
    heard: Shared,
    _stop: std::sync::mpsc::Sender<()>,
}

impl Recording {
    async fn start(source: Source) -> Result<Self> {
        let heard = Shared::default();
        let (stop, stopped) = std::sync::mpsc::channel::<()>();
        let (tell, opened) = tokio::sync::oneshot::channel();
        let shared = heard.clone();
        std::thread::spawn(move || match open(source, &shared) {
            Ok(_stream) => {
                let _ = tell.send(Ok(()));
                // Ends when the other half is dropped.
                let _ = stopped.recv();
            }
            Err(e) => {
                let _ = tell.send(Err(e));
            }
        });
        opened
            .await
            .map_err(|_| AppError::new(Code::Internal, "The recording thread stopped"))??;
        Ok(Self { heard, _stop: stop })
    }

    fn so_far(&self) -> Result<(Vec<f32>, u32)> {
        let heard = lock(&self.heard);
        match &heard.failed {
            Some(message) => Err(no_input(message)),
            None => Ok((heard.samples.clone(), heard.rate)),
        }
    }
}

/// The fingerprint of mono samples at any rate.
pub fn print_of(samples: &[f32], rate: u32) -> Result<Fingerprint> {
    if rate == RATE {
        return Ok(fingerprint(samples));
    }
    let stereo: Vec<f32> = samples.iter().flat_map(|&s| [s, s]).collect();
    let mut resample = Resample::new(rate, RATE)?;
    let mut out = resample.push(&stereo)?;
    out.extend(resample.finish()?);
    let mono: Vec<f32> = out.iter().step_by(2).copied().collect();
    Ok(fingerprint(&mono))
}

/// Asks about longer and longer recordings until one is known. `None` when none is.
async fn listen(
    recognizer: &impl Recognizer,
    so_far: impl Fn() -> Result<(Vec<f32>, u32)>,
) -> Result<Option<Song>> {
    let started = tokio::time::Instant::now();
    for seconds in ASK_AT {
        tokio::time::sleep_until(started + Duration::from_secs(seconds)).await;
        let (samples, rate) = so_far()?;
        let print = tauri::async_runtime::spawn_blocking(move || print_of(&samples, rate))
            .await
            .map_err(|e| AppError::new(Code::Internal, e.to_string()))??;
        if print.is_empty() {
            continue;
        }
        if let Some(song) = recognizer.ask(&print).await? {
            return Ok(Some(song));
        }
    }
    Ok(None)
}

/// The recording under way, if any; sending on it ends it.
#[derive(Default)]
pub struct Listening(Mutex<Option<watch::Sender<bool>>>);

impl Listening {
    /// Takes the place of whatever was under way.
    fn begin(&self) -> watch::Receiver<bool> {
        let (stop, stopped) = watch::channel(false);
        self.stop();
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(stop);
        stopped
    }

    fn stop(&self) {
        // Dropping it ends the wait as well.
        self.0.lock().unwrap_or_else(PoisonError::into_inner).take();
    }
}

/// Records from `source` until the song is known, 12 seconds pass, or it is stopped. Only
/// called when the user presses the button.
#[tauri::command]
pub async fn recognize_start(app: AppHandle, source: Source) -> Result<Option<Song>> {
    let mut stopped = app.state::<Listening>().begin();
    let shazam = Shazam(app.state::<AppState>().web.clone());
    let work = async {
        let recording = Recording::start(source).await?;
        let asked = Instant::now();
        let found = listen(&shazam, || recording.so_far()).await;
        tracing::debug!("recognition took {:?}", asked.elapsed());
        found
    };
    tokio::select! {
        found = work => found,
        _ = stopped.changed() => Ok(None),
    }
}

#[tauri::command]
pub fn recognize_stop(listening: State<'_, Listening>) {
    listening.stop();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct Fake {
        asked: AtomicUsize,
        knows_after: usize,
    }

    #[async_trait]
    impl Recognizer for Fake {
        async fn ask(&self, _: &Fingerprint) -> Result<Option<Song>> {
            let before = self.asked.fetch_add(1, Ordering::SeqCst);
            Ok((before >= self.knows_after).then(|| Song {
                title: "Song".into(),
                artist: "Artist".into(),
            }))
        }
    }

    fn fake(knows_after: usize) -> Fake {
        Fake {
            asked: AtomicUsize::new(0),
            knows_after,
        }
    }

    fn sound() -> Result<(Vec<f32>, u32)> {
        let wave = |i: usize| {
            let note = [440.0f32, 990.0, 1500.0][i / 12_000 % 3];
            (std::f32::consts::TAU * note * i as f32 / 48_000.0).sin() * 0.5
        };
        Ok(((0..48_000 * 4).map(wave).collect(), 48_000))
    }

    #[tokio::test(start_paused = true)]
    async fn asks_again_with_more_until_known() {
        let service = fake(1);
        let found = listen(&service, sound).await.unwrap().unwrap();
        assert_eq!(found.title, "Song");
        assert_eq!(service.asked.load(Ordering::SeqCst), 2);
        assert_eq!(listen(&fake(9), sound).await.unwrap(), None);
    }

    #[tokio::test(start_paused = true)]
    async fn silence_is_never_sent() {
        let service = fake(0);
        let silent = || Ok((vec![0.0; 200_000], 48_000));
        assert_eq!(listen(&service, silent).await.unwrap(), None);
        assert_eq!(service.asked.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn stopping_wakes_the_wait() {
        let listening = Listening::default();
        let mut first = listening.begin();
        let mut second = listening.begin();
        assert!(first.changed().await.is_err());
        listening.stop();
        assert!(second.changed().await.is_err());
    }

    #[test]
    fn reads_the_answer() {
        let known = json!({ "matches": [{}], "track": { "title": "Hello", "subtitle": "Adele" } });
        assert_eq!(song(&known).unwrap().artist, "Adele");
        assert_eq!(song(&json!({ "matches": [] })), None);
    }

    #[test]
    fn tags_look_like_uuids_and_differ() {
        let one = tag().unwrap();
        assert_eq!(one.len(), 36);
        assert_ne!(one, tag().unwrap());
    }
}
