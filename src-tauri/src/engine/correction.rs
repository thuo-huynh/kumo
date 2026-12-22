//! Headphone correction: a profile's preamp and filters on the way out. A GraphicEQ
//! curve is matched with third-octave peak filters.

use std::sync::{Arc, Mutex};

use super::biquad::Biquad;
use super::core::Processor;
use crate::profile::{Filter, Kind, Profile};

/// The profile in use now; changed from outside the engine thread.
pub type Selected = Arc<Mutex<Option<Arc<Profile>>>>;

/// Third octaves from 20 Hz to 20 kHz, and the Q that suits them.
const BANDS: usize = 31;
const BAND_Q: f64 = 4.32;
const FIT_ROUNDS: usize = 40;
/// Seconds to move from one profile to another.
const FADE: f64 = 0.02;

/// The curve at `hz`, straight lines over a logarithmic axis, flat past its ends.
fn curve_at(curve: &[(f64, f64)], hz: f64) -> f64 {
    let after = curve.partition_point(|&(f, _)| f < hz);
    let Some(&(f1, g1)) = curve.get(after) else {
        return curve.last().map_or(0.0, |p| p.1);
    };
    let Some(&(f0, g0)) = after.checked_sub(1).and_then(|i| curve.get(i)) else {
        return g1;
    };
    g0 + (g1 - g0) * (hz / f0).ln() / (f1 / f0).ln()
}

/// The overall level of the curve, and the filters for what is left of it.
fn fit(curve: &[(f64, f64)], rate: u32) -> (f64, Vec<Biquad>) {
    let centres: Vec<f64> = (0..BANDS)
        .map(|i| 20.0 * 2f64.powf(i as f64 / 3.0))
        .filter(|&hz| hz < f64::from(rate) * 0.45)
        .collect();
    let level = centres.iter().map(|&f| curve_at(curve, f)).sum::<f64>() / centres.len() as f64;
    let wanted: Vec<f64> = centres
        .iter()
        .map(|&f| curve_at(curve, f) - level)
        .collect();
    let mut gains = wanted.clone();
    let build = |gains: &[f64]| -> Vec<Biquad> {
        centres
            .iter()
            .zip(gains)
            .map(|(&hz, &gain_db)| {
                let filter = Filter {
                    kind: Kind::Peak,
                    hz,
                    gain_db,
                    q: BAND_Q,
                };
                Biquad::new(&filter, rate)
            })
            .collect()
    };
    // Neighbours overlap, so the gains are corrected until the sum is right.
    for _ in 0..FIT_ROUNDS {
        let filters = build(&gains);
        for (i, &hz) in centres.iter().enumerate() {
            let got: f64 = filters.iter().map(|f| f.response_db(hz, rate)).sum();
            gains[i] = (gains[i] + 0.5 * (wanted[i] - got)).clamp(-30.0, 30.0);
        }
    }
    (level, build(&gains))
}

/// One profile made ready for one sample rate.
struct Chain {
    gain: f64,
    filters: Vec<Biquad>,
}

impl Chain {
    fn new(profile: Option<&Profile>, rate: u32) -> Self {
        let Some(profile) = profile else {
            return Self {
                gain: 1.0,
                filters: Vec::new(),
            };
        };
        let mut preamp = profile.preamp_db;
        let mut filters: Vec<Biquad> = profile
            .filters
            .iter()
            .map(|f| Biquad::new(f, rate))
            .collect();
        if !profile.curve.is_empty() {
            let (level, bands) = fit(&profile.curve, rate);
            preamp += level;
            filters.extend(bands);
        }
        Self {
            gain: 10f64.powf(preamp / 20.0),
            filters,
        }
    }

    fn next(&mut self, channel: usize, x: f32) -> f32 {
        let mut y = f64::from(x) * self.gain;
        for filter in &mut self.filters {
            y = filter.next(channel, y);
        }
        y as f32
    }
}

pub struct Correction {
    selected: Selected,
    profile: Option<Arc<Profile>>,
    rate: u32,
    chain: Chain,
    /// The chain being left, and how far away from it this is, 0 to 1.
    old: Option<(Chain, f32)>,
}

impl Correction {
    pub fn new(selected: Selected) -> Self {
        Self {
            selected,
            profile: None,
            rate: 48_000,
            chain: Chain::new(None, 48_000),
            old: None,
        }
    }

    fn follow(&mut self) {
        // Never waits: the next block will do.
        let Ok(selected) = self.selected.try_lock() else {
            return;
        };
        let same = match (&*selected, &self.profile) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (a, b) => a.is_none() && b.is_none(),
        };
        if same {
            return;
        }
        self.profile = selected.clone();
        drop(selected);
        let next = Chain::new(self.profile.as_deref(), self.rate);
        self.old = Some((std::mem::replace(&mut self.chain, next), 0.0));
    }
}

impl Processor for Correction {
    fn process(&mut self, frames: &mut [f32]) {
        self.follow();
        if self.old.is_none() && self.profile.is_none() {
            return;
        }
        let step = (1.0 / (f64::from(self.rate) * FADE)) as f32;
        for frame in frames.chunks_exact_mut(2) {
            let dry = [frame[0], frame[1]];
            for (channel, sample) in frame.iter_mut().enumerate() {
                *sample = self.chain.next(channel, dry[channel]);
            }
            if let Some((old, mix)) = &mut self.old {
                *mix = (*mix + step).min(1.0);
                for (channel, sample) in frame.iter_mut().enumerate() {
                    let was = old.next(channel, dry[channel]);
                    *sample = was + (*sample - was) * *mix;
                }
                if *mix >= 1.0 {
                    self.old = None;
                }
            }
        }
    }

    fn boosts(&self) -> bool {
        self.profile.is_some() || self.old.is_some()
    }

    fn reset(&mut self) {
        self.old = None;
        for filter in &mut self.chain.filters {
            filter.reset();
        }
    }

    fn set_rate(&mut self, rate: u32) {
        self.rate = rate;
        self.old = None;
        self.chain = Chain::new(self.profile.as_deref(), rate);
    }
}
