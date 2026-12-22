//! The engine's commands. They are not `async`, so they arrive in the order sent.

use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};

use tauri::{AppHandle, Emitter, Manager, State};

use super::analysis::Analysis;
use super::core::Archive;
use super::http::{Http, NewUrl};
use super::runtime::{self, Command};
use super::sink::{CpalSink, Sink};
use super::sound::{Sound, Transition};
use crate::error::{AppError, Code, Result};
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

/// The network the engine and the analysis read through.
pub fn network(app: &AppHandle) -> Result<Http> {
    let refresher = app.clone();
    Ok(Http::new(
        Http::client()?,
        tauri::async_runtime::handle().inner().clone(),
        move |old| new_url(refresher.clone(), old),
    ))
}

/// Analyses go to the database under the video whose audio the URL is.
struct Database(AppHandle);

impl Archive for Database {
    fn known(&self, url: &str) -> Option<Analysis> {
        let state = self.0.state::<AppState>();
        let video = state.streams.video_of(url)?;
        state.library.analysis(&video).ok().flatten()
    }

    fn keep(&self, url: &str, analysis: &Analysis) {
        let state = self.0.state::<AppState>();
        if let Some(video) = state.streams.video_of(url) {
            if let Err(e) = state.library.save_analysis(&video, analysis) {
                tracing::warn!("analysis not kept: {e:?}");
            }
        }
    }
}

fn start(app: AppHandle) -> Result<Sender<Command>> {
    Ok(runtime::spawn(
        Arc::new(network(&app)?),
        Some(Box::new(Database(app.clone()))),
        || Ok(Box::new(CpalSink::open()?) as Box<dyn Sink>),
        move |report| {
            let _ = app.emit("engine", report);
        },
    ))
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
pub fn engine_prepare(
    app: AppHandle,
    handle: State<Handle>,
    url: Option<String>,
    session: u64,
    transition: Transition,
) -> Result<()> {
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
