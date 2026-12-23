//! How the user wants it to sound, as Settings send it.

use serde::Deserialize;

use super::loudness::Level;

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Sound {
    /// Equalizer gains in dB, lowest band first; all zero when it is off.
    pub eq: [f32; 10],
    /// Volume normalization.
    pub normalize: bool,
    pub loudness: Level,
    /// Cut long pauses short.
    pub trim_silence: bool,
    /// Even out voices.
    pub voice_boost: bool,
}

/// How the prepared stream is to follow the one playing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Transition {
    /// Seconds both are heard, one fading out as the other fades in; 0 is gapless.
    pub crossfade: f64,
    /// Match beats and swap the bass where both tempos are sure.
    pub auto_mix: bool,
}
