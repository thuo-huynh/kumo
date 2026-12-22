//! A 10-band equalizer. Gains glide to a new setting, so a change never clicks; with
//! every gain at zero the signal passes through untouched.

use super::biquad::Biquad;
use super::core::Processor;
use crate::profile::{Filter, Kind};

/// Hz, one octave apart.
pub const BANDS: [f64; 10] = [
    31.0, 62.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0,
];
/// dB either way.
pub const RANGE: f32 = 12.0;
const Q: f64 = 1.41;
/// Frames between two steps of the glide, and the largest step in dB.
const STEP_FRAMES: usize = 32;
const STEP_DB: f32 = 0.25;

pub struct Equalizer {
    rate: u32,
    target: [f32; 10],
    current: [f32; 10],
    bands: [Biquad; 10],
}

impl Equalizer {
    pub fn new(rate: u32) -> Self {
        Self {
            rate,
            target: [0.0; 10],
            current: [0.0; 10],
            bands: Default::default(),
        }
    }

    /// dB for each band; all zero turns it off.
    pub fn set(&mut self, gains: [f32; 10]) {
        self.target = gains.map(|g| {
            if g.is_finite() {
                g.clamp(-RANGE, RANGE)
            } else {
                0.0
            }
        });
    }

    pub fn is_active(&self) -> bool {
        self.target != [0.0; 10] || self.current != [0.0; 10]
    }

    fn tune(&mut self, band: usize) {
        // A band too close to the top of this rate is left flat.
        let gain_db = if BANDS[band] < f64::from(self.rate) * 0.45 {
            f64::from(self.current[band])
        } else {
            0.0
        };
        let filter = Filter {
            kind: Kind::Peak,
            hz: BANDS[band],
            gain_db,
            q: Q,
        };
        self.bands[band].tune(&filter, self.rate);
    }

    fn glide(&mut self) {
        for band in 0..BANDS.len() {
            let left = self.target[band] - self.current[band];
            if left != 0.0 {
                self.current[band] = if left.abs() <= STEP_DB {
                    self.target[band]
                } else {
                    self.current[band] + STEP_DB.copysign(left)
                };
                self.tune(band);
            }
        }
    }
}

impl Processor for Equalizer {
    fn process(&mut self, frames: &mut [f32]) {
        for block in frames.chunks_mut(STEP_FRAMES * 2) {
            if !self.is_active() {
                return;
            }
            self.glide();
            for frame in block.chunks_exact_mut(2) {
                for (channel, sample) in frame.iter_mut().enumerate() {
                    for band in &mut self.bands {
                        *sample = band.run(channel, *sample);
                    }
                }
            }
        }
    }

    fn reset(&mut self) {
        // Nothing before to glide from.
        self.current = self.target;
        for band in 0..BANDS.len() {
            self.bands[band].reset();
            self.tune(band);
        }
    }

    fn set_rate(&mut self, rate: u32) {
        self.rate = rate;
        for band in 0..BANDS.len() {
            self.bands[band].reset();
            self.tune(band);
        }
    }
}
