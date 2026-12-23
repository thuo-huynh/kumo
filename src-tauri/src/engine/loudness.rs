//! Integrated loudness after ITU-R BS.1770: K-weighted, in overlapping 400 ms blocks,
//! with the quiet ones gated out. Also the sample peak.

use serde::{Deserialize, Serialize};

use super::biquad::Biquad;
use crate::profile::{Filter, Kind};

/// The most a quiet Track is turned up, or a loud one down, in dB.
const MOST: f64 = 12.0;
/// The same where peaks may go past full scale and the limiter has to hold them.
const MOST_LIMITED: f64 = 8.0;

/// How loud volume normalization makes every Track.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Level {
    Quiet,
    #[default]
    Normal,
    Loud,
    VeryLoud,
}

impl Level {
    /// In LUFS.
    fn target(self) -> f64 {
        match self {
            Level::Quiet => -19.0,
            Level::Normal => -14.0,
            Level::Loud => -11.0,
            Level::VeryLoud => -7.0,
        }
    }

    /// Whether the limiter may have to press the peaks down to get there.
    fn limited(self) -> bool {
        matches!(self, Level::Loud | Level::VeryLoud)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Loudness {
    /// LUFS.
    pub integrated: f64,
    /// Largest sample, 0 to about 1.
    pub peak: f32,
}

impl Loudness {
    /// What to multiply by. Only the two loud levels may push the peak past full scale.
    pub fn gain(&self, level: Level) -> f32 {
        let most = if level.limited() { MOST_LIMITED } else { MOST };
        let db = (level.target() - self.integrated).clamp(-MOST, most);
        let gain = 10f64.powf(db / 20.0) as f32;
        if level.limited() {
            return gain;
        }
        gain.min(1.0 / self.peak.max(f32::MIN_POSITIVE)).max(0.0)
    }
}

pub struct Meter {
    shelf: Biquad,
    highpass: Biquad,
    /// Frames in 100 ms.
    step: usize,
    filled: usize,
    sum: f64,
    /// Mean square of each 100 ms, both channels added.
    steps: Vec<f64>,
    peak: f32,
}

impl Meter {
    pub fn new(rate: u32) -> Self {
        let shelf = Filter {
            kind: Kind::HighShelf,
            hz: 1500.0,
            gain_db: 4.0,
            q: std::f64::consts::FRAC_1_SQRT_2,
        };
        let highpass = Filter {
            kind: Kind::HighPass,
            hz: 38.0,
            gain_db: 0.0,
            q: 0.5,
        };
        Self {
            shelf: Biquad::new(&shelf, rate),
            highpass: Biquad::new(&highpass, rate),
            step: (rate as usize / 10).max(1),
            filled: 0,
            sum: 0.0,
            steps: Vec::new(),
            peak: 0.0,
        }
    }

    /// Stereo interleaved.
    pub fn push(&mut self, frames: &[f32]) {
        for frame in frames.chunks_exact(2) {
            for (channel, &sample) in frame.iter().enumerate() {
                self.peak = self.peak.max(sample.abs());
                let weighted = self.highpass.run(channel, self.shelf.run(channel, sample));
                self.sum += f64::from(weighted) * f64::from(weighted);
            }
            self.filled += 1;
            if self.filled == self.step {
                self.steps.push(self.sum / self.step as f64);
                (self.sum, self.filled) = (0.0, 0);
            }
        }
    }

    /// Nothing when all of it was silence.
    pub fn loudness(&self) -> Option<Loudness> {
        let lufs = |power: f64| -0.691 + 10.0 * power.log10();
        let size = 4.min(self.steps.len().max(1));
        let blocks: Vec<f64> = self
            .steps
            .windows(size)
            .map(|w| w.iter().sum::<f64>() / size as f64)
            .filter(|&p| lufs(p) > -70.0)
            .collect();
        let mean = |b: &[f64]| b.iter().sum::<f64>() / b.len() as f64;
        if blocks.is_empty() {
            return None;
        }
        let gate = lufs(mean(&blocks)) - 10.0;
        let loud: Vec<f64> = blocks.into_iter().filter(|&p| lufs(p) > gate).collect();
        (!loud.is_empty()).then(|| Loudness {
            integrated: lufs(mean(&loud)),
            peak: self.peak,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(amplitude: f32, seconds: usize) -> Vec<f32> {
        (0..48_000 * seconds)
            .flat_map(|i| {
                let s = amplitude * (std::f32::consts::TAU * 997.0 * i as f32 / 48_000.0).sin();
                [s, s]
            })
            .collect()
    }

    #[test]
    fn measures_a_reference_tone_and_gates_silence() {
        // A full-scale 997 Hz sine in both channels is 0 LUFS.
        let mut meter = Meter::new(48_000);
        meter.push(&tone(0.1, 3));
        let measured = meter.loudness().unwrap();
        assert!((measured.integrated + 20.0).abs() < 0.1, "{measured:?}");
        meter.push(&vec![0.0; 48_000 * 10]);
        assert!((meter.loudness().unwrap().integrated + 20.0).abs() < 0.3);
        assert_eq!(Meter::new(48_000).loudness(), None);
    }

    #[test]
    fn the_gain_never_clips() {
        let quiet_but_peaky = Loudness {
            integrated: -30.0,
            peak: 0.8,
        };
        for level in [Level::Quiet, Level::Normal] {
            assert!(quiet_but_peaky.gain(level) * 0.8 <= 1.0001);
        }
    }

    #[test]
    fn each_level_has_its_target_and_the_loud_ones_a_limit() {
        let measured = Loudness {
            integrated: -14.0,
            peak: 0.1,
        };
        let db = |level| 20.0 * measured.gain(level).log10();
        assert!((db(Level::Quiet) + 5.0).abs() < 0.01);
        assert!(db(Level::Normal).abs() < 0.01);
        assert!((db(Level::Loud) - 3.0).abs() < 0.01);
        assert!((db(Level::VeryLoud) - 7.0).abs() < 0.01);
        let quiet = Loudness {
            integrated: -40.0,
            peak: 0.1,
        };
        assert!((20.0 * quiet.gain(Level::VeryLoud).log10() - 8.0).abs() < 0.01);
    }

    #[test]
    fn very_loud_does_not_clip() {
        let mut sound: Vec<f32> = tone(0.05, 1);
        sound.extend(tone(0.95, 1));
        sound.extend(tone(0.2, 1));
        let mut meter = Meter::new(48_000);
        meter.push(&sound);
        let gain = meter.loudness().unwrap().gain(Level::VeryLoud).max(2.5);
        sound.iter_mut().for_each(|s| *s *= gain);
        assert!(sound.iter().any(|s| s.abs() > 1.0));
        crate::engine::limiter::Limiter::new(48_000).process(&mut sound);
        assert!(sound.iter().all(|s| s.abs() <= 1.0));
    }
}
