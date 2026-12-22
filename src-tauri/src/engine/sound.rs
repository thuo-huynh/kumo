//! How the user wants it to sound, as Settings send it.

use serde::Deserialize;

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Sound {
    /// Equalizer gains in dB, lowest band first; all zero when it is off.
    pub eq: [f32; 10],
    /// Volume normalization.
    pub normalize: bool,
}
