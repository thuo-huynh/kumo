//! A 10-band equalizer. Gains glide to a new setting, so a change never clicks; with
//! every gain at zero the signal passes through untouched.

use super::core::Processor;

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

/// A second-order filter, transposed direct form II, for one stereo pair.
#[derive(Debug, Clone, Copy)]
pub struct Biquad {
    b: [f64; 3],
    a: [f64; 2],
    state: [[f64; 2]; 2],
}

impl Default for Biquad {
    fn default() -> Self {
        Self {
            b: [1.0, 0.0, 0.0],
            a: [0.0, 0.0],
            state: [[0.0; 2]; 2],
        }
    }
}

impl Biquad {
    fn set(&mut self, b: [f64; 3], a: [f64; 3]) {
        self.b = b.map(|x| x / a[0]);
        self.a = [a[1] / a[0], a[2] / a[0]];
    }

    /// The peaking filter of the Audio EQ Cookbook.
    pub fn peaking(&mut self, rate: u32, hz: f64, db: f64) {
        let gain = 10f64.powf(db / 40.0);
        let w = std::f64::consts::TAU * hz / f64::from(rate);
        let alpha = w.sin() / (2.0 * Q);
        let cos = w.cos();
        self.set(
            [1.0 + alpha * gain, -2.0 * cos, 1.0 - alpha * gain],
            [1.0 + alpha / gain, -2.0 * cos, 1.0 - alpha / gain],
        );
    }

    /// A shelf from `hz` up.
    pub fn high_shelf(&mut self, rate: u32, hz: f64, db: f64, q: f64) {
        let gain = 10f64.powf(db / 40.0);
        let w = std::f64::consts::TAU * hz / f64::from(rate);
        let (cos, alpha) = (w.cos(), w.sin() / (2.0 * q));
        let root = 2.0 * gain.sqrt() * alpha;
        let (up, down) = (gain + 1.0, gain - 1.0);
        self.set(
            [
                gain * (up + down * cos + root),
                -2.0 * gain * (down + up * cos),
                gain * (up + down * cos - root),
            ],
            [
                up - down * cos + root,
                2.0 * (down - up * cos),
                up - down * cos - root,
            ],
        );
    }

    pub fn highpass(&mut self, rate: u32, hz: f64, q: f64) {
        let w = std::f64::consts::TAU * hz / f64::from(rate);
        let (cos, alpha) = (w.cos(), w.sin() / (2.0 * q));
        self.set(
            [(1.0 + cos) / 2.0, -(1.0 + cos), (1.0 + cos) / 2.0],
            [1.0 + alpha, -2.0 * cos, 1.0 - alpha],
        );
    }

    pub fn run(&mut self, channel: usize, x: f32) -> f32 {
        let x = f64::from(x);
        let s = &mut self.state[channel];
        let y = self.b[0] * x + s[0];
        s[0] = self.b[1] * x - self.a[0] * y + s[1];
        s[1] = self.b[2] * x - self.a[1] * y;
        y as f32
    }

    pub fn clear(&mut self) {
        self.state = [[0.0; 2]; 2];
    }
}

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

    pub fn set_rate(&mut self, rate: u32) {
        self.rate = rate;
        for band in 0..BANDS.len() {
            self.bands[band].clear();
            self.tune(band);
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
        let db = if BANDS[band] < f64::from(self.rate) * 0.45 {
            f64::from(self.current[band])
        } else {
            0.0
        };
        self.bands[band].peaking(self.rate, BANDS[band], db);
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
            self.bands[band].clear();
            self.tune(band);
        }
    }
}
