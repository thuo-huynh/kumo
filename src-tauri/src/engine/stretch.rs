//! Changes the tempo without changing the pitch (WSOLA): short windows of the input are
//! laid down at a fixed pace, each taken from near where the tempo says, at the spot
//! that best carries on from the one before.

/// Frames in a window, and between two windows going out.
const WINDOW: usize = 2048;
const HOP: usize = WINDOW / 2;
/// How far from its nominal place a window may be taken.
const SEARCH: usize = 512;

pub struct Stretch {
    /// Stereo interleaved input still of use.
    input: Vec<f32>,
    /// Input frame the next window nominally starts at.
    nominal: f64,
    /// Where the last window was taken from.
    last: Option<usize>,
    /// The second half of the last window, faded, to be added to the next.
    tail: Vec<f32>,
    /// Frames made and not yet pulled.
    ready: Vec<f32>,
    finishing: bool,
}

impl Default for Stretch {
    fn default() -> Self {
        Self {
            input: Vec::new(),
            nominal: 0.0,
            last: None,
            tail: vec![0.0; HOP * 2],
            ready: Vec::new(),
            finishing: false,
        }
    }
}

fn hann(i: usize) -> f32 {
    0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / WINDOW as f32).cos()
}

impl Stretch {
    /// Stereo interleaved, as much as there is.
    pub fn push(&mut self, frames: &[f32]) {
        self.input.extend_from_slice(frames);
        self.finishing = false;
    }

    /// No more is coming: what is held can all be given out.
    pub fn finish(&mut self) {
        self.finishing = true;
    }

    /// Frames of input not yet heard in what was pulled.
    pub fn buffered(&self, speed: f64) -> f64 {
        let unplayed = (self.input.len() / 2) as f64 - self.nominal;
        unplayed.max(0.0) + (self.ready.len() / 2) as f64 * speed
    }

    fn sample(&self, at: usize) -> f32 {
        self.input.get(at).copied().unwrap_or(0.0)
    }

    fn similarity(&self, a: usize, b: usize) -> f32 {
        let mono = |at: usize| self.sample(at * 2) + self.sample(at * 2 + 1);
        let (mut product, mut energy) = (0.0f32, 1e-9f32);
        for i in (0..HOP).step_by(4) {
            let (x, y) = (mono(a + i), mono(b + i));
            product += x * y;
            energy += y * y;
        }
        product / energy.sqrt()
    }

    /// Lays down one window. False when more input is needed.
    fn step(&mut self, speed: f64) -> bool {
        let at = self.nominal.round() as usize;
        let frames = self.input.len() / 2;
        let follow = self.last.map_or(at, |l| l + HOP);
        let wanted = (at + SEARCH + WINDOW).max(follow + WINDOW);
        // At the end, what lies beyond the input reads as silence.
        if wanted > frames && (!self.finishing || at >= frames) {
            return false;
        }
        let taken = if self.last.is_none() {
            at
        } else {
            (at.saturating_sub(SEARCH)..=at + SEARCH)
                .step_by(4)
                .max_by(|&a, &b| {
                    self.similarity(follow, a)
                        .total_cmp(&self.similarity(follow, b))
                })
                .unwrap_or(at)
        };
        for i in 0..HOP * 2 {
            let frame = i / 2;
            let sample = self.sample(taken * 2 + i);
            // The very first window has nothing to fade in over.
            let rising = if self.last.is_none() {
                sample
            } else {
                sample * hann(frame) + self.tail[i]
            };
            self.ready.push(rising);
            self.tail[i] = self.sample(taken * 2 + HOP * 2 + i) * hann(HOP + frame);
        }
        self.last = Some(taken);
        self.nominal += HOP as f64 * speed;
        self.forget();
        true
    }

    /// Drops the input no window can reach any more.
    fn forget(&mut self) {
        let behind = (self.nominal as usize)
            .saturating_sub(SEARCH)
            .min(self.last.unwrap_or(0))
            .min(self.input.len() / 2);
        self.input.drain(..behind * 2);
        self.nominal -= behind as f64;
        self.last = self.last.map(|l| l - behind);
    }

    /// Fills the start of `out` at `speed` times the tempo and says how many samples.
    pub fn pull(&mut self, out: &mut [f32], speed: f64) -> usize {
        while self.ready.len() < out.len() && self.step(speed) {}
        let samples = self.ready.len().min(out.len()) & !1;
        for (slot, sample) in out.iter_mut().zip(self.ready.drain(..samples)) {
            *slot = sample;
        }
        samples
    }

    /// What is left, as it is, for going back to normal speed without a gap.
    pub fn drain(mut self) -> Vec<f32> {
        let from = match self.last {
            // Carries on from the window laid down last.
            Some(last) => (last + HOP) * 2,
            None => 0,
        };
        let rest = self.input.get(from..).unwrap_or_default();
        self.ready.extend_from_slice(rest);
        self.ready
    }
}
