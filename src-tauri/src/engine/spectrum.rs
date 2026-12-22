//! What the visualizer draws: the frames on their way out, reduced to a few bands of
//! the moment being heard. A `Processor` that only reads.

use std::f32::consts::PI;
use std::sync::{Arc, Mutex};

use realfft::num_complex::Complex;
use realfft::{RealFftPlanner, RealToComplex};

use super::core::Processor;

pub const BANDS: usize = 48;
/// Samples per spectrum.
const WINDOW: usize = 2048;
/// Mono samples kept: the 200 ms queued at 192 kHz, and a window.
const KEPT: usize = 1 << 16;
const LOWEST_HZ: f32 = 40.0;
const HIGHEST_HZ: f32 = 16_000.0;
/// This far below full scale draws as nothing.
const FLOOR_DB: f32 = -70.0;

struct State {
    ring: Vec<f32>,
    next: usize,
    on: bool,
    rate: u32,
}

/// Shared between the chain, which writes, and the engine thread, which asks.
#[derive(Clone)]
pub struct Tap {
    state: Arc<Mutex<State>>,
    fft: Arc<dyn RealToComplex<f32>>,
}

impl Default for Tap {
    fn default() -> Self {
        Self {
            state: Arc::new(Mutex::new(State {
                ring: vec![0.0; KEPT],
                next: 0,
                on: false,
                rate: 48_000,
            })),
            fft: RealFftPlanner::new().plan_fft_forward(WINDOW),
        }
    }
}

impl Tap {
    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Off, nothing is kept.
    pub fn set_on(&self, on: bool) {
        let mut state = self.state();
        if on && !state.on {
            state.ring.fill(0.0);
        }
        state.on = on;
    }

    pub fn is_on(&self) -> bool {
        self.state().on
    }

    /// Levels from 0 to 1, low bands first, for the window that ends `queued` frames
    /// before the newest one: what the listener hears now.
    pub fn bands(&self, queued: usize) -> Vec<f32> {
        let mut input = vec![0.0f32; WINDOW];
        let rate = {
            let state = self.state();
            let from = state.next + KEPT - queued.min(KEPT - WINDOW) - WINDOW;
            for (i, sample) in input.iter_mut().enumerate() {
                let hann = 0.5 - 0.5 * (2.0 * PI * i as f32 / WINDOW as f32).cos();
                *sample = state.ring[(from + i) % KEPT] * hann;
            }
            state.rate as f32
        };
        let mut output: Vec<Complex<f32>> = self.fft.make_output_vec();
        if self.fft.process(&mut input, &mut output).is_err() {
            return vec![0.0; BANDS];
        }
        // Bands of equal width on a logarithmic axis; each shows its loudest bin.
        let step = (HIGHEST_HZ / LOWEST_HZ).powf(1.0 / BANDS as f32);
        let bin = |band: usize| LOWEST_HZ * step.powi(band as i32) * WINDOW as f32 / rate;
        (0..BANDS)
            .map(|band| {
                let from = (bin(band).round() as usize).min(output.len() - 1);
                let to = (bin(band + 1).round() as usize).clamp(from + 1, output.len());
                let loudest = output[from..to]
                    .iter()
                    .map(|c| c.norm())
                    .fold(0.0, f32::max);
                // A full-scale tone reaches a quarter of the window through Hann.
                let db = 20.0 * (loudest * 4.0 / WINDOW as f32).max(1e-9).log10();
                (1.0 - db / FLOOR_DB).clamp(0.0, 1.0)
            })
            .collect()
    }
}

impl Processor for Tap {
    fn process(&mut self, frames: &mut [f32]) {
        let mut state = self.state();
        if !state.on {
            return;
        }
        for frame in frames.chunks_exact(2) {
            let next = state.next;
            state.ring[next] = (frame[0] + frame[1]) / 2.0;
            state.next = (next + 1) % KEPT;
        }
    }

    fn reset(&mut self) {
        self.state().ring.fill(0.0);
    }

    fn set_rate(&mut self, rate: u32) {
        self.state().rate = rate;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tone_shows_in_its_band_once_it_is_the_one_heard() {
        let mut tap = Tap::default();
        tap.set_on(true);
        let tone = |hz: f32| -> Vec<f32> {
            (0..9600)
                .flat_map(|i| {
                    let s = (2.0 * PI * hz * i as f32 / 48_000.0).sin();
                    [s, s]
                })
                .collect()
        };
        let loudest = |bands: &[f32]| {
            (0..bands.len())
                .max_by(|&a, &b| bands[a].total_cmp(&bands[b]))
                .unwrap()
        };
        tap.process(&mut tone(100.0));
        tap.process(&mut tone(5000.0));
        // 40 Hz * 400^(band / 48): 100 Hz is in band 7, 5 kHz in band 38.
        let now = tap.bands(0);
        assert_eq!(now.len(), BANDS);
        assert_eq!(loudest(&now), 38);
        assert!(now[38] > 0.9 && now[10] < 0.2);
        // With 9600 frames still queued, the listener is on the first tone.
        let heard = tap.bands(9600);
        assert!((6..=8).contains(&loudest(&heard)), "{}", loudest(&heard));
    }
}
