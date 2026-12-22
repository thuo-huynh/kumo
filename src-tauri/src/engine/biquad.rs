//! Second-order filters (the RBJ cookbook), for the equalizer, loudness measuring,
//! beat-matched mixes and headphone correction.

use std::f64::consts::PI;

use crate::profile::{Filter, Kind};

#[derive(Debug, Clone, Copy)]
pub struct Biquad {
    b: [f64; 3],
    a: [f64; 2],
    /// Transposed direct form II, per channel.
    state: [[f64; 2]; 2],
}

/// Passes everything.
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
    pub fn new(filter: &Filter, rate: u32) -> Self {
        let mut biquad = Self::default();
        biquad.tune(filter, rate);
        biquad
    }

    /// New coefficients; what went before is kept, so a gliding filter does not click.
    pub fn tune(&mut self, filter: &Filter, rate: u32) {
        let rate = f64::from(rate);
        // Above Nyquist there is nothing to filter.
        let w = 2.0 * PI * filter.hz.min(rate * 0.49) / rate;
        let (sin, cos) = w.sin_cos();
        let alpha = sin / (2.0 * filter.q);
        let a = 10f64.powf(filter.gain_db / 40.0);
        let shelf = 2.0 * a.sqrt() * alpha;
        let (b0, b1, b2, a0, a1, a2) = match filter.kind {
            Kind::Peak => (
                1.0 + alpha * a,
                -2.0 * cos,
                1.0 - alpha * a,
                1.0 + alpha / a,
                -2.0 * cos,
                1.0 - alpha / a,
            ),
            Kind::LowShelf => (
                a * (a + 1.0 - (a - 1.0) * cos + shelf),
                2.0 * a * (a - 1.0 - (a + 1.0) * cos),
                a * (a + 1.0 - (a - 1.0) * cos - shelf),
                a + 1.0 + (a - 1.0) * cos + shelf,
                -2.0 * (a - 1.0 + (a + 1.0) * cos),
                a + 1.0 + (a - 1.0) * cos - shelf,
            ),
            Kind::HighShelf => (
                a * (a + 1.0 + (a - 1.0) * cos + shelf),
                -2.0 * a * (a - 1.0 + (a + 1.0) * cos),
                a * (a + 1.0 + (a - 1.0) * cos - shelf),
                a + 1.0 - (a - 1.0) * cos + shelf,
                2.0 * (a - 1.0 - (a + 1.0) * cos),
                a + 1.0 - (a - 1.0) * cos - shelf,
            ),
            Kind::LowPass => (
                (1.0 - cos) / 2.0,
                1.0 - cos,
                (1.0 - cos) / 2.0,
                1.0 + alpha,
                -2.0 * cos,
                1.0 - alpha,
            ),
            Kind::HighPass => (
                (1.0 + cos) / 2.0,
                -(1.0 + cos),
                (1.0 + cos) / 2.0,
                1.0 + alpha,
                -2.0 * cos,
                1.0 - alpha,
            ),
            Kind::Notch => (1.0, -2.0 * cos, 1.0, 1.0 + alpha, -2.0 * cos, 1.0 - alpha),
        };
        self.b = [b0 / a0, b1 / a0, b2 / a0];
        self.a = [a1 / a0, a2 / a0];
    }

    /// `next`, on the samples of the output.
    pub fn run(&mut self, channel: usize, x: f32) -> f32 {
        self.next(channel, f64::from(x)) as f32
    }

    pub fn next(&mut self, channel: usize, x: f64) -> f64 {
        let s = &mut self.state[channel];
        let y = self.b[0] * x + s[0];
        s[0] = self.b[1] * x - self.a[0] * y + s[1];
        s[1] = self.b[2] * x - self.a[1] * y;
        y
    }

    pub fn reset(&mut self) {
        self.state = Default::default();
    }

    /// The gain at `hz`, in dB.
    pub fn response_db(&self, hz: f64, rate: u32) -> f64 {
        let w = 2.0 * PI * hz / f64::from(rate);
        let power = |c: [f64; 3]| {
            let re = c[0] + c[1] * w.cos() + c[2] * (2.0 * w).cos();
            let im = c[1] * w.sin() + c[2] * (2.0 * w).sin();
            re * re + im * im
        };
        10.0 * (power(self.b) / power([1.0, self.a[0], self.a[1]])).log10()
    }
}
