//! The engine's commands. They are not `async`, so they arrive in the order sent.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, Weak};

use tauri::{AppHandle, Emitter, Manager, State};

use super::analysis::Analysis;
use super::core::{Archive, Processor};
use super::correction::{Correction, Selected};
use super::crossfeed::Crossfeed;
use super::http::{Http, NewUrl};
use super::media::Media;
use super::runtime::{self, Command, Setup};
use super::sink::{self, CpalSink, Sink, Want};
use super::sound::{Sound, Transition};
use crate::error::{AppError, Code, Result};
use crate::output::OutputDevice;
use crate::settings::{AudioEngine, Settings};
use crate::AppState;

/// The engine thread, started by the first command.
#[derive(Default)]
pub struct Handle(Mutex<Option<Sender<Command>>>, Tone, Heard);

/// The streams the engine has open, by their URL, for whoever wants to read along.
#[derive(Default)]
struct Heard(Mutex<Vec<(String, Weak<Media>)>>);

impl Heard {
    fn add(&self, url: &str, media: &Arc<Media>) {
        let mut open = self.0.lock().unwrap_or_else(|e| e.into_inner());
        open.retain(|(_, media)| media.strong_count() > 0);
        open.push((url.to_string(), Arc::downgrade(media)));
    }

    fn find(&self, is: impl Fn(&str) -> bool) -> Option<Arc<Media>> {
        // `is` may ask the database, which the engine thread must not wait for.
        let open = self.0.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let (_, media) = open.iter().rev().find(|(url, _)| is(url))?;
        media.upgrade()
    }
}

/// The audio of `source` as the engine plays it, if it does. Read it with `Cancel::quiet`.
pub fn heard(app: &AppHandle, source: &str) -> Option<Arc<Media>> {
    let state = app.state::<AppState>();
    let is = |url: &str| crate::playback::video_of(&state, url).as_deref() == Some(source);
    app.state::<Handle>().2.find(is)
}

/// What the processors are set to, changed from outside the engine thread.
#[derive(Default, Clone)]
struct Tone {
    crossfeed: Arc<AtomicBool>,
    correction: Selected,
    /// The id of the output device in use.
    device: Arc<Mutex<String>>,
}

fn new_url(app: AppHandle, old: String) -> NewUrl {
    Box::pin(async move {
        let state = app.state::<AppState>();
        state.max.refresh(&state.streams, &old).await
    })
}

/// The network the engine and the analysis read through.
pub fn network(app: &AppHandle) -> Result<Http> {
    let (refresher, app) = (app.clone(), app.clone());
    Ok(Http::new(
        Http::client()?,
        tauri::async_runtime::handle().inner().clone(),
        move |old| new_url(refresher.clone(), old),
    )
    .with_local(move |url| crate::playback::local(&app, url)))
}

/// Analyses go to the database under the video whose audio the URL is.
struct Database(AppHandle);

impl Archive for Database {
    fn known(&self, url: &str) -> Option<Analysis> {
        let state = self.0.state::<AppState>();
        let video = crate::playback::video_of(&state, url)?;
        state.library.analysis(&video).ok().flatten()
    }

    fn keep(&self, url: &str, analysis: &Analysis) {
        let state = self.0.state::<AppState>();
        if let Some(video) = crate::playback::video_of(&state, url) {
            if let Err(e) = state.library.save_analysis(&video, analysis) {
                tracing::warn!("analysis not kept: {e:?}");
            }
        }
    }

    fn opened(&self, url: &str, media: &Arc<Media>) {
        self.0.state::<Handle>().2.add(url, media);
    }
}

fn start(app: AppHandle) -> Result<Sender<Command>> {
    let network = network(&app)?;
    let settings = app.state::<AppState>().settings.get();
    let tone = app.state::<Handle>().1.clone();
    tone.crossfeed.store(settings.crossfeed, Ordering::Relaxed);
    // The equalizer is the core's own, between these two.
    let setup = Setup {
        archive: Some(Box::new(Database(app.clone()))),
        correction: vec![Box::new(Correction::new(tone.correction.clone())) as Box<dyn Processor>],
        processors: vec![Box::new(Crossfeed::new(tone.crossfeed.clone())) as Box<dyn Processor>],
    };
    let tuned = app.clone();
    let open = move |want: &Want| {
        let (sink, device) = open(want)?;
        *tuned
            .state::<Handle>()
            .1
            .device
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = device;
        // Reads the database, which this thread must not wait for: it feeds the output.
        let app = tuned.clone();
        std::thread::spawn(move || retune(&app));
        Ok(sink)
    };
    let sender = runtime::spawn_with(Arc::new(network), setup, open, move |report| {
        let _ = app.emit("engine", report);
    });
    let _ = sender.send(output_command(&settings));
    Ok(sender)
}

/// The device and mode asked for, or the shared default when they cannot be had; with
/// the id of the device opened.
fn open(want: &Want) -> Result<(Box<dyn Sink>, String)> {
    let device = want.device.as_deref();
    #[cfg(windows)]
    if want.exclusive {
        match crate::win::exclusive::ExclusiveSink::open(device, want.rate) {
            Ok(sink) => {
                let id = sink.device().to_string();
                return Ok((Box::new(sink), id));
            }
            Err(e) => tracing::warn!("exclusive mode: {e}"),
        }
    }
    let sink = CpalSink::open(device)?;
    let id = sink.device().to_string();
    Ok((Box::new(sink), id))
}

/// Gives the device in use its headphone profile.
pub fn retune(app: &AppHandle) {
    let tone = &app.state::<Handle>().1;
    let device = tone
        .device
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    let profile = app
        .state::<AppState>()
        .library
        .profile_for(&device)
        .unwrap_or_else(|e| {
            tracing::warn!("headphone profile: {e}");
            None
        });
    // Another device was opened meanwhile, and has a retune of its own.
    if *tone.device.lock().unwrap_or_else(|e| e.into_inner()) != device {
        return;
    }
    let mut selected = tone.correction.lock().unwrap_or_else(|e| e.into_inner());
    // The same profile read again is not a change.
    if selected.as_deref() != profile.as_deref() {
        *selected = profile;
    }
}

fn output_command(settings: &Settings) -> Command {
    Command::Output {
        device: Some(settings.output_device.clone()).filter(|d| !d.is_empty()),
        exclusive: settings.wasapi_exclusive,
    }
}

/// Sends to the engine only if it was started.
fn notify(app: &AppHandle, command: Command) {
    let handle = app.state::<Handle>();
    let sender = handle.0.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(sender) = sender.as_ref() {
        let _ = sender.send(command);
    }
}

/// Settings were saved, or devices came or went.
pub fn apply(app: &AppHandle) {
    let settings = app.state::<AppState>().settings.get();
    app.state::<Handle>()
        .1
        .crossfeed
        .store(settings.crossfeed, Ordering::Relaxed);
    notify(app, output_command(&settings));
}

/// The output in use was unplugged. Sent from here, not by way of the WebView, so
/// nothing is heard on the speakers in the meantime.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn pause_now(app: &AppHandle) {
    notify(app, Command::Pause);
}

/// The device the native engine was told to use; `None` when that engine is not in use.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn chosen_device(app: &AppHandle) -> Option<String> {
    let settings = app.state::<AppState>().settings.get();
    Some(settings.output_device)
        .filter(|d| settings.audio_engine == AudioEngine::Native && !d.is_empty())
}

#[tauri::command]
pub fn engine_visualize(app: AppHandle, handle: State<Handle>, on: bool) -> Result<()> {
    send(app, handle, Command::Visualize(on))
}

#[tauri::command]
pub async fn output_devices() -> Result<Vec<OutputDevice>> {
    tauri::async_runtime::spawn_blocking(sink::devices)
        .await
        .map_err(|e| AppError::new(Code::Internal, e.to_string()))?
}

fn send(app: AppHandle, handle: State<Handle>, command: Command) -> Result<()> {
    let mut sender = handle.0.lock().unwrap_or_else(|e| e.into_inner());
    if sender.is_none() {
        *sender = Some(start(app)?);
    }
    let stopped = || AppError::new(Code::Internal, "The audio engine stopped");
    sender
        .as_ref()
        .ok_or_else(stopped)?
        .send(command)
        .map_err(|_| stopped())
}

/// The engine reads from the same hosts as the Phone remote and casting, and no others.
fn media_url(url: String) -> Result<String> {
    if crate::remote::loadable(&url) {
        Ok(url)
    } else {
        Err(AppError::new(Code::InvalidInput, "Not an audio stream"))
    }
}

#[tauri::command]
pub fn engine_load(app: AppHandle, handle: State<Handle>, url: String, session: u64) -> Result<()> {
    let url = media_url(url)?;
    send(app, handle, Command::Load { url, session })
}

#[tauri::command]
pub fn engine_prepare(
    app: AppHandle,
    handle: State<Handle>,
    url: Option<String>,
    session: u64,
    transition: Transition,
) -> Result<()> {
    let url = url.map(media_url).transpose()?;
    send(
        app,
        handle,
        Command::Prepare {
            url,
            session,
            transition,
        },
    )
}

#[tauri::command]
pub fn engine_play(app: AppHandle, handle: State<Handle>) -> Result<()> {
    send(app, handle, Command::Play)
}

#[tauri::command]
pub fn engine_pause(app: AppHandle, handle: State<Handle>) -> Result<()> {
    send(app, handle, Command::Pause)
}

#[tauri::command]
pub fn engine_seek(
    app: AppHandle,
    handle: State<Handle>,
    seconds: f64,
    session: u64,
) -> Result<()> {
    send(app, handle, Command::Seek { seconds, session })
}

#[tauri::command]
pub fn engine_volume(app: AppHandle, handle: State<Handle>, volume: f32) -> Result<()> {
    send(app, handle, Command::Volume(volume))
}

#[tauri::command]
pub fn engine_sound(app: AppHandle, handle: State<Handle>, sound: Sound) -> Result<()> {
    send(app, handle, Command::Sound(sound))
}

#[tauri::command]
pub fn engine_speed(app: AppHandle, handle: State<Handle>, speed: f64) -> Result<()> {
    send(app, handle, Command::Speed(speed))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stream_is_found_while_it_is_open() {
        struct Nothing;
        impl crate::engine::media::Network for Nothing {
            fn fetch(
                &self,
                _: &str,
                _: u64,
                _: u64,
            ) -> std::result::Result<crate::engine::media::Part, crate::engine::media::FetchError>
            {
                Err(crate::engine::media::FetchError::Failed("none".into()))
            }
            fn refresh(&self, url: &str) -> Result<String> {
                Ok(url.into())
            }
        }
        let open = |url: &str| {
            let limits = crate::engine::media::Limits::default();
            Arc::new(Media::open(Arc::new(Nothing), url.into(), limits))
        };
        let heard = Heard::default();
        let (a, b) = (open("a"), open("b"));
        heard.add("a", &a);
        heard.add("b", &b);
        assert!(Arc::ptr_eq(&heard.find(|url| url == "a").unwrap(), &a));
        drop(a);
        assert!(heard.find(|url| url == "a").is_none());
        heard.add("c", &b);
        assert_eq!(heard.0.lock().unwrap().len(), 2);
    }

    #[test]
    fn only_audio_streams_are_loaded() {
        let stream = "https://rr1.googlevideo.com/videoplayback?x=1";
        assert_eq!(media_url(stream.into()).unwrap(), stream);
        for other in ["http://127.0.0.1/admin", "file:///etc/passwd", "u"] {
            assert!(media_url(other.into()).is_err(), "{other}");
        }
    }
}
