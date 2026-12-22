//! One cast: the Player's engine calls go to the device, what the device does comes back
//! as engine events, and losing it ends the session without losing the position.

use std::sync::Arc;
use std::time::Duration;

use serde::Serialize;
use tokio::sync::mpsc;
use tokio::time::{sleep_until, Instant, MissedTickBehavior};

use super::proxy::Proxy;
use super::{Media, Renderer, State, Status, TrackMeta};
use crate::error::{AppError, Code, Result};
use crate::remote::{AudioEvent, DeskAudio};

/// How long after a load the seek and play that belong to it may still arrive.
const SETTLE: Duration = Duration::from_millis(150);
/// Unanswered polls in a row before the device counts as lost.
const MISSES: u32 = 3;

/// What the desktop WebView is told.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum CastEvent {
    #[serde(rename_all = "camelCase")]
    Audio {
        session: u64,
        load_id: u64,
        event: AudioEvent,
        position: f64,
        duration: f64,
    },
    /// The device was lost; the Player keeps the position and offers to go on here.
    Lost { session: u64 },
}

/// The desktop WebView; faked in tests.
pub trait Desktop: Send + Sync {
    fn send(&self, event: CastEvent);
}

struct Command {
    message: DeskAudio,
    track: Option<TrackMeta>,
}

/// Dropping it stops the device and closes the proxy.
pub struct Session {
    pub id: u64,
    tx: mpsc::UnboundedSender<Command>,
}

impl Session {
    pub fn start(
        id: u64,
        renderer: Box<dyn Renderer>,
        proxy: Proxy,
        desktop: Arc<dyn Desktop>,
        every: Duration,
    ) -> Self {
        let (tx, rx) = mpsc::unbounded_channel();
        let cast = Cast {
            id,
            renderer,
            proxy,
            desktop,
            load: None,
            queued: None,
            misses: 0,
        };
        tokio::spawn(cast.run(rx, every));
        Self { id, tx }
    }

    /// An engine call from the Player; `track` belongs to a load.
    pub fn send(&self, message: DeskAudio, track: Option<TrackMeta>) {
        // A lost session has stopped listening, and has said so.
        let _ = self.tx.send(Command { message, track });
    }
}

struct Load {
    id: u64,
    media: Media,
    want_play: bool,
    /// Played out or failed: Play starts it again from `resume`.
    over: bool,
    resume: f64,
    last: State,
}

/// The device cannot be reached any more.
struct Lost;

struct Cast {
    id: u64,
    renderer: Box<dyn Renderer>,
    proxy: Proxy,
    desktop: Arc<dyn Desktop>,
    load: Option<Load>,
    /// Read while looking for a newer volume; next in line.
    queued: Option<Command>,
    misses: u32,
}

impl Cast {
    async fn run(mut self, mut rx: mpsc::UnboundedReceiver<Command>, every: Duration) {
        let mut tick = tokio::time::interval(every);
        tick.set_missed_tick_behavior(MissedTickBehavior::Delay);
        let lost = loop {
            if let Some(command) = self.queued.take() {
                if self.apply(command, &mut rx).await.is_err() {
                    break true;
                }
                continue;
            }
            let done = tokio::select! {
                biased;
                command = rx.recv() => match command {
                    Some(command) => self.apply(command, &mut rx).await,
                    None => break false,
                },
                _ = tick.tick() => self.poll().await,
            };
            if done.is_err() {
                break true;
            }
        };
        self.proxy.clear();
        self.renderer.close().await;
        if lost {
            self.desktop.send(CastEvent::Lost { session: self.id });
        }
    }

    fn emit(&self, event: AudioEvent, position: f64, duration: f64) {
        if let Some(load) = &self.load {
            self.desktop.send(CastEvent::Audio {
                session: self.id,
                load_id: load.id,
                event,
                position,
                duration: if duration > 0.0 {
                    duration
                } else {
                    load.media.track.duration_sec
                },
            });
        }
    }

    /// A call that failed: lost when unreachable, otherwise the Track's own error.
    fn check(&mut self, result: Result<()>) -> std::result::Result<(), Lost> {
        match result {
            Ok(()) => Ok(()),
            Err(e) if e.code == Code::Network => {
                tracing::warn!("cast device: {e}");
                Err(Lost)
            }
            Err(e) => {
                self.fail(&e);
                Ok(())
            }
        }
    }

    fn fail(&mut self, error: &AppError) {
        tracing::warn!("cast: {error}");
        self.emit(AudioEvent::Error, 0.0, 0.0);
        if let Some(load) = &mut self.load {
            load.over = true;
        }
    }

    async fn apply(
        &mut self,
        command: Command,
        rx: &mut mpsc::UnboundedReceiver<Command>,
    ) -> std::result::Result<(), Lost> {
        let Command { message, track } = command;
        match message {
            DeskAudio::Load { load_id, url } => {
                let mut next = (load_id, url, track.unwrap_or_default());
                let (mut at, mut play, mut volume) = (0.0, false, None);
                // The Player loads, seeks and plays in a burst; a device takes them as one.
                let until = Instant::now() + SETTLE;
                loop {
                    let command = tokio::select! {
                        command = rx.recv() => command,
                        _ = sleep_until(until) => break,
                    };
                    let Some(Command { message, track }) = command else {
                        break;
                    };
                    match message {
                        DeskAudio::Load { load_id, url } => {
                            next = (load_id, url, track.unwrap_or_default());
                            (at, play) = (0.0, false);
                        }
                        DeskAudio::Play => play = true,
                        DeskAudio::Pause => play = false,
                        DeskAudio::Seek { position } => at = position,
                        DeskAudio::Volume { volume: v, muted } => volume = Some((v, muted)),
                        // Speakers and TVs play at their own speed.
                        DeskAudio::Speed { .. } => {}
                    }
                }
                let (load_id, url, track) = next;
                if let Some((volume, muted)) = volume {
                    let result = self.renderer.set_volume(volume, muted).await;
                    self.check(result)?;
                }
                self.load(load_id, &url, track, at, play).await
            }
            DeskAudio::Play => {
                let Some(load) = &mut self.load else {
                    return Ok(());
                };
                load.want_play = true;
                if load.over {
                    let (media, at) = (load.media.clone(), load.resume);
                    load.over = false;
                    load.resume = 0.0;
                    load.last = State::Idle;
                    let result = self.renderer.load(&media, at, true).await;
                    self.check(result)
                } else {
                    let result = self.renderer.play().await;
                    self.check(result)
                }
            }
            DeskAudio::Pause => {
                let Some(load) = &mut self.load else {
                    return Ok(());
                };
                load.want_play = false;
                load.last = State::Paused;
                if load.over {
                    return Ok(());
                }
                let result = self.renderer.pause().await;
                self.check(result)
            }
            DeskAudio::Seek { position } => {
                let Some(load) = &mut self.load else {
                    return Ok(());
                };
                if load.over {
                    load.resume = position;
                    return Ok(());
                }
                let result = self.renderer.seek(position).await;
                self.check(result)
            }
            DeskAudio::Speed { .. } => Ok(()),
            DeskAudio::Volume {
                mut volume,
                mut muted,
            } => {
                // A dragged slider sends far more than a device can take; the last one counts.
                while let Ok(next) = rx.try_recv() {
                    match next.message {
                        DeskAudio::Volume {
                            volume: v,
                            muted: m,
                        } => (volume, muted) = (v, m),
                        _ => {
                            self.queued = Some(next);
                            break;
                        }
                    }
                }
                let result = self.renderer.set_volume(volume, muted).await;
                self.check(result)
            }
        }
    }

    async fn load(
        &mut self,
        id: u64,
        url: &str,
        track: TrackMeta,
        at: f64,
        play: bool,
    ) -> std::result::Result<(), Lost> {
        let published = self.proxy.publish(url).await;
        let mut load = Load {
            id,
            media: Media {
                url: String::new(),
                content_type: String::new(),
                track,
            },
            want_play: play,
            over: false,
            resume: 0.0,
            last: State::Idle,
        };
        match published {
            Ok((url, content_type)) => {
                load.media.url = url;
                load.media.content_type = content_type;
            }
            // The internet failed, not the device.
            Err(e) => {
                self.load = Some(load);
                self.fail(&e);
                return Ok(());
            }
        }
        let media = load.media.clone();
        self.load = Some(load);
        let result = self.renderer.load(&media, at, play).await;
        let loaded = result.is_ok();
        self.check(result)?;
        if loaded {
            self.emit(AudioEvent::Loadedmetadata, at, 0.0);
        }
        Ok(())
    }

    async fn poll(&mut self) -> std::result::Result<(), Lost> {
        let status = match self.renderer.poll().await {
            Ok(status) => status,
            Err(e) => {
                self.misses += 1;
                tracing::warn!("cast device: {e}");
                return if self.misses >= MISSES {
                    Err(Lost)
                } else {
                    Ok(())
                };
            }
        };
        self.misses = 0;
        let Some(load) = &mut self.load else {
            return Ok(());
        };
        if load.over {
            return Ok(());
        }
        let Status {
            state,
            position,
            duration,
        } = status;
        let changed = load.last != state;
        let want_play = load.want_play;
        load.last = state;
        match state {
            State::Idle => {}
            State::Playing => {
                if changed && want_play {
                    self.emit(AudioEvent::Playing, position, duration);
                }
                self.emit(AudioEvent::Timeupdate, position, duration);
            }
            State::Paused => self.emit(AudioEvent::Timeupdate, position, duration),
            State::Buffering => {
                if changed && want_play {
                    self.emit(AudioEvent::Waiting, position, duration);
                }
            }
            State::Finished => {
                load.over = true;
                self.emit(AudioEvent::Ended, position, duration);
            }
            State::Failed => {
                load.over = true;
                self.emit(AudioEvent::Error, position, duration);
            }
            State::Gone => return Err(Lost),
        }
        Ok(())
    }
}
