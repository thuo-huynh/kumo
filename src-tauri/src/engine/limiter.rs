//! The last step when something may have made the signal louder than full scale: the
//! level is pulled down at once and let back slowly, so nothing clips.

/// Seconds to come most of the way back.
const RELEASE: f32 = 0.25;

pub struct Limiter {
    gain: f32,
    release: f32,
}

impl Limiter {
    pub fn new(rate: u32) -> Self {
        Self {
            gain: 1.0,
            release: 1.0 - (-1.0 / (rate as f32 * RELEASE)).exp(),
        }
    }

    pub fn reset(&mut self) {
        self.gain = 1.0;
    }

    /// Stereo interleaved. Below full scale the samples are left exactly as they are.
    pub fn process(&mut self, frames: &mut [f32]) {
        for frame in frames.chunks_exact_mut(2) {
            let peak = frame[0].abs().max(frame[1].abs());
            if peak * self.gain > 1.0 {
                self.gain = 1.0 / peak;
            }
            if self.gain < 1.0 {
                frame[0] *= self.gain;
                frame[1] *= self.gain;
                self.gain += (1.0 - self.gain) * self.release;
                if self.gain > 0.9999 {
                    self.gain = 1.0;
                }
            }
        }
    }
}
