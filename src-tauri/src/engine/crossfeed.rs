//! Crossfeed for headphones: a little of each channel's low end reaches the other ear,
//! as it would from loudspeakers. What is the same in both channels is not changed.

use std::f32::consts::PI;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use super::core::Processor;

/// Above this the head shades the far ear.
const CUTOFF_HZ: f32 = 700.0;
/// The share of the low end that crosses over.
const AMOUNT: f32 = 0.3;
/// Seconds to fade in or out.
const RAMP: f32 = 0.02;

pub struct Crossfeed {
    enabled: Arc<AtomicBool>,
    rate: u32,
    /// The low end of each channel.
    low: [f32; 2],
    amount: f32,
}

impl Crossfeed {
    pub fn new(enabled: Arc<AtomicBool>) -> Self {
        Self {
            enabled,
            rate: 48_000,
            low: [0.0; 2],
            amount: 0.0,
        }
    }
}

impl Processor for Crossfeed {
    fn process(&mut self, frames: &mut [f32]) {
        let target = if self.enabled.load(Ordering::Relaxed) {
            AMOUNT
        } else {
            0.0
        };
        let step = AMOUNT / (self.rate as f32 * RAMP);
        let smooth = 1.0 - (-2.0 * PI * CUTOFF_HZ / self.rate as f32).exp();
        for frame in frames.chunks_exact_mut(2) {
            for (low, &sample) in self.low.iter_mut().zip(frame.iter()) {
                *low += smooth * (sample - *low);
            }
            self.amount += (target - self.amount).clamp(-step, step);
            let across = self.amount * (self.low[1] - self.low[0]);
            frame[0] += across;
            frame[1] -= across;
        }
    }

    fn reset(&mut self) {
        self.low = [0.0; 2];
    }

    fn set_rate(&mut self, rate: u32) {
        self.rate = rate;
    }
}
