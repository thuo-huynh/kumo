//! The engine's commands. They are not `async`, so they arrive in the order sent.

use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};

use tauri::{AppHandle, Emitter, Manager, State};

use super::http::{Http, NewUrl};
use super::runtime::{self, Command};
use super::sink::{self, CpalSink, Sink, Want};
use crate::error::{AppError, Code, Result};
use crate::output::OutputDevice;
use crate::settings::{AudioEngine, Settings};
use crate::AppState;

/// The engine thread, started by the first command.
#[derive(Default)]
pub struct Handle(Mutex<Option<Sender<Command>>>);

fn new_url(app: AppHandle, old: String) -> NewUrl {
    Box::pin(async move {
        let state = app.state::<AppState>();
        let video = state
            .streams
            .video_of(&old)
            .ok_or_else(|| AppError::new(Code::Stream, "The stream URL expired"))?;
        Ok(state.streams.resolve(&video, true).await?.url)
    })
}

fn start(app: AppHandle) -> Result<Sender<Command>> {
    let refresher = app.clone();
    let network = Http::new(
        Http::client()?,
        tauri::async_runtime::handle().inner().clone(),
        move |old| new_url(refresher.clone(), old),
    );
    let settings = app.state::<AppState>().settings.get();
    let sender = runtime::spawn(Arc::new(network), open, move |report| {
        let _ = app.emit("engine", report);
    });
    let _ = sender.send(output_command(&settings));
    Ok(sender)
}

/// The device and mode asked for, or the shared default when they cannot be had.
fn open(want: &Want) -> Result<Box<dyn Sink>> {
    let device = want.device.as_deref();
    #[cfg(windows)]
    if want.exclusive {
        match crate::win::exclusive::ExclusiveSink::open(device, want.rate) {
            Ok(sink) => return Ok(Box::new(sink)),
            Err(e) => tracing::warn!("exclusive mode: {e}"),
        }
    }
    Ok(Box::new(CpalSink::open(device)?))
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

#[tauri::command]
pub fn engine_load(app: AppHandle, handle: State<Handle>, url: String, session: u64) -> Result<()> {
    send(app, handle, Command::Load { url, session })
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
