//! Volume changes glide there, so they never click.

/// Seconds from silence to full volume.
const RAMP: f32 = 0.01;

pub struct Gain {
    current: f32,
    step: f32,
}

impl Gain {
    pub fn new(rate: u32) -> Self {
        Self {
            current: 0.0,
            step: 1.0 / (rate as f32 * RAMP),
        }
    }

    /// The next frames do not follow the last ones: fade in, so the joint never clicks.
    pub fn restart(&mut self) {
        self.current = 0.0;
    }

    pub fn is_silent(&self) -> bool {
        self.current == 0.0
    }

    /// The gain for the next frame on the way to `target`.
    pub fn next(&mut self, target: f32) -> f32 {
        self.current += (target - self.current).clamp(-self.step, self.step);
        self.current
    }
}
