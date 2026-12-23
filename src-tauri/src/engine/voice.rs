//! Voice boost: brings quiet speakers up to the loud ones and clears rumble away.

use super::biquad::Biquad;
use crate::profile::{Filter, Kind};

/// Above this the level is held back, this many times.
const THRESHOLD_DB: f32 = -26.0;
const RATIO: f32 = 3.0;
/// Given back afterwards; the limiter catches what this takes too far.
const MAKEUP_DB: f32 = 9.0;
/// Below this there is no voice, only a room, which must not come up.
const FLOOR_DB: f32 = -50.0;
const ATTACK: f32 = 0.005;
const RELEASE: f32 = 0.2;

pub struct Voice {
    on: bool,
    rumble: Biquad,
    presence: Biquad,
    /// The level now, as amplitude.
    level: f32,
    gain: f32,
    attack: f32,
    release: f32,
}

impl Voice {
    pub fn new(rate: u32) -> Self {
        let filter = |kind, hz, gain_db, q| {
            Biquad::new(
                &Filter {
                    kind,
                    hz,
                    gain_db,
                    q,
                },
                rate,
            )
        };
        let pace = |seconds: f32| 1.0 - (-1.0 / (rate as f32 * seconds)).exp();
        Self {
            on: false,
            rumble: filter(Kind::HighPass, 80.0, 0.0, std::f64::consts::FRAC_1_SQRT_2),
            presence: filter(Kind::Peak, 3000.0, 3.0, 0.8),
            level: 0.0,
            gain: 1.0,
            attack: pace(ATTACK),
            release: pace(RELEASE),
        }
    }

    pub fn set_rate(&mut self, rate: u32) {
        *self = Self {
            on: self.on,
            ..Self::new(rate)
        };
    }

    pub fn set(&mut self, on: bool) {
        self.on = on;
    }

    pub fn is_on(&self) -> bool {
        self.on
    }

    pub fn reset(&mut self) {
        self.rumble.reset();
        self.presence.reset();
        (self.level, self.gain) = (0.0, 1.0);
    }

    /// Stereo interleaved.
    pub fn process(&mut self, frames: &mut [f32]) {
        if !self.on {
            return;
        }
        for frame in frames.chunks_exact_mut(2) {
            for (channel, sample) in frame.iter_mut().enumerate() {
                let clean = self.rumble.run(channel, *sample);
                *sample = self.presence.run(channel, clean);
            }
            let peak = frame[0].abs().max(frame[1].abs());
            let pace = if peak > self.level {
                self.attack
            } else {
                self.release
            };
            self.level += (peak - self.level) * pace;
            let level_db = 20.0 * self.level.max(1e-6).log10();
            let gain_db = if level_db < FLOOR_DB {
                0.0
            } else {
                MAKEUP_DB - (level_db - THRESHOLD_DB).max(0.0) * (1.0 - 1.0 / RATIO)
            };
            // Coming up from the room to the voice takes as long as letting go.
            self.gain += (10f32.powf(gain_db / 20.0) - self.gain) * self.attack;
            frame[0] *= self.gain;
            frame[1] *= self.gain;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;

    /// The level of a 500 Hz tone of `amplitude` after a second of it.
    fn after(voice: &mut Voice, amplitude: f32) -> f32 {
        let mut frames: Vec<f32> = (0..RATE * 2)
            .map(|i| {
                let t = (i / 2) as f32 / RATE as f32;
                amplitude * (std::f32::consts::TAU * 500.0 * t).sin()
            })
            .collect();
        voice.process(&mut frames);
        frames[RATE as usize..]
            .iter()
            .fold(0.0, |peak, s| peak.max(s.abs()))
    }

    #[test]
    fn brings_quiet_and_loud_voices_together() {
        let mut voice = Voice::new(RATE);
        assert_eq!(after(&mut voice, 0.05), after(&mut Voice::new(RATE), 0.05));
        voice.set(true);
        let (quiet, loud) = (after(&mut voice, 0.05), after(&mut voice, 0.5));
        assert!(quiet > 0.1, "{quiet}");
        // Ten times apart before.
        assert!(loud / quiet < 4.0, "{loud} {quiet}");
        // A quiet room stays quiet.
        voice.reset();
        assert!(after(&mut voice, 0.001) < 0.0015);
    }
}
