//! Casting: a speaker or TV on the local network plays the current Track, fetching it
//! from a proxy that exists only while casting. Every protocol sits behind `Renderer`,
//! and nothing here owns playback: the Player in the desktop WebView decides.

pub mod chromecast;
pub mod commands;
pub mod discovery;
pub mod proxy;
pub mod session;
pub mod upnp;

use async_trait::async_trait;
use serde::{Deserialize, Serialize};

use crate::error::Result;

/// The Track, as a device shows it.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackMeta {
    pub title: String,
    pub artists: Vec<String>,
    pub cover: Option<String>,
    pub duration_sec: f64,
}

/// What a device is given to play.
#[derive(Debug, Clone, PartialEq)]
pub struct Media {
    /// On the proxy, never on YouTube.
    pub url: String,
    pub content_type: String,
    pub track: TrackMeta,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum State {
    /// Nothing loaded.
    #[default]
    Idle,
    Buffering,
    Playing,
    Paused,
    /// The Track played to its end.
    Finished,
    /// The device could not play it.
    Failed,
    /// Someone else took the device over, or stopped it there.
    Gone,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Status {
    pub state: State,
    pub position: f64,
    /// Zero when the device does not know.
    pub duration: f64,
}

/// A connected device that plays. An error with `Code::Network` means it cannot be
/// reached; any other means it refused what was asked.
#[async_trait]
pub trait Renderer: Send {
    /// True when the device cannot be trusted to play WebM/Opus.
    fn needs_aac(&self) -> bool {
        false
    }
    /// The device's own volume, 0 to 1.
    async fn current_volume(&mut self) -> Result<f64>;
    async fn load(&mut self, media: &Media, at: f64, autoplay: bool) -> Result<()>;
    async fn play(&mut self) -> Result<()>;
    async fn pause(&mut self) -> Result<()>;
    async fn seek(&mut self, position: f64) -> Result<()>;
    async fn set_volume(&mut self, volume: f64, muted: bool) -> Result<()>;
    /// Asked about once a second, which also keeps the connection alive.
    async fn poll(&mut self) -> Result<Status>;
    /// Stops playback on the device, as far as it still listens.
    async fn close(&mut self);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Chromecast,
    Dlna,
    Sonos,
}

#[cfg(test)]
mod tests;
