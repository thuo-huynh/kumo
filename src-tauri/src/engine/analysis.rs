//! What a Track sounds like, from all of its samples: loudness, tempo and where the
//! bars fall, and musical key. What cannot be told with some certainty is left empty.

use rustfft::num_complex::Complex;
use rustfft::FftPlanner;

use super::loudness::{Loudness, Meter};

/// Tempo, bars and key are read from a mono copy at about this rate.
const RATE: u32 = 12_000;
/// Only this much of a long mix is read for them.
const MOST_SECONDS: usize = 600;
const SLOWEST: f64 = 70.0;
const FASTEST: f64 = 190.0;
const WINDOW: usize = 512;
const HOP: usize = 128;
/// Where in its window a sudden sound shows as an onset.
const LAG: usize = 384;
const BEATS_PER_BAR: usize = 4;
const SILENCE: f32 = 0.001;
/// The least a beat must rise by, summed over the spectrum in log magnitude.
const MIN_ONSET: f64 = 3.0;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Analysis {
    pub loudness: Option<Loudness>,
    pub bpm: Option<f64>,
    /// Seconds to the first beat that starts a bar.
    pub downbeat: Option<f64>,
    /// How sure the tempo is, 0 to 1.
    pub confidence: f64,
    /// 0 to 11 are C to B major, 12 to 23 C to B minor.
    pub key: Option<u8>,
    /// Seconds to where the sound stops.
    pub end: f64,
}

pub struct Analyzer {
    meter: Meter,
    rate: u32,
    /// Frames averaged into one of the mono copy.
    fold: usize,
    sum: f32,
    held: usize,
    mono: Vec<f32>,
    frames: u64,
    last_loud: u64,
}

impl Analyzer {
    pub fn new(rate: u32) -> Self {
        Self {
            meter: Meter::new(rate),
            rate,
            fold: ((rate + RATE / 2) / RATE).max(1) as usize,
            sum: 0.0,
            held: 0,
            mono: Vec::new(),
            frames: 0,
            last_loud: 0,
        }
    }

    /// Stereo interleaved, at the rate given.
    pub fn push(&mut self, frames: &[f32]) {
        self.meter.push(frames);
        let most = MOST_SECONDS * self.rate as usize / self.fold;
        for frame in frames.chunks_exact(2) {
            self.frames += 1;
            if frame[0].abs().max(frame[1].abs()) >= SILENCE {
                self.last_loud = self.frames;
            }
            self.sum += (frame[0] + frame[1]) / 2.0;
            self.held += 1;
            if self.held == self.fold {
                if self.mono.len() < most {
                    self.mono.push(self.sum / self.fold as f32);
                }
                (self.sum, self.held) = (0.0, 0);
            }
        }
    }

    pub fn finish(self) -> Analysis {
        let rate = f64::from(self.rate) / self.fold as f64;
        let tempo = tempo(&self.mono, rate);
        Analysis {
            loudness: self.meter.loudness(),
            bpm: tempo.map(|t| t.bpm),
            downbeat: tempo.map(|t| t.downbeat),
            confidence: tempo.map_or(0.0, |t| t.confidence),
            key: key(&self.mono, rate),
            end: self.last_loud as f64 / f64::from(self.rate),
        }
    }
}

/// Magnitude spectra of overlapping Hann windows.
fn spectra(samples: &[f32], size: usize, hop: usize, mut each: impl FnMut(&[f32])) {
    let fft = FftPlanner::<f32>::new().plan_fft_forward(size);
    let window: Vec<f32> = (0..size)
        .map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / size as f32).cos())
        .collect();
    let mut buffer = vec![Complex::default(); size];
    let mut magnitudes = vec![0.0; size / 2];
    let mut at = 0;
    while at + size <= samples.len() {
        for (i, slot) in buffer.iter_mut().enumerate() {
            *slot = Complex::new(samples[at + i] * window[i], 0.0);
        }
        fft.process(&mut buffer);
        for (m, c) in magnitudes.iter_mut().zip(&buffer) {
            *m = c.norm();
        }
        each(&magnitudes);
        at += hop;
    }
}

#[derive(Debug, Clone, Copy)]
struct Tempo {
    bpm: f64,
    downbeat: f64,
    confidence: f64,
}

/// How much of `envelope` falls on a beat every `period` steps from `phase`.
fn on_beats(envelope: &[f32], period: f64, phase: f64) -> f64 {
    let (mut sum, mut beats) = (0.0, 0);
    let mut at = phase;
    while (at.round() as usize) < envelope.len() {
        sum += f64::from(envelope[at.round() as usize]);
        beats += 1;
        at += period;
    }
    sum / f64::from(beats.max(1))
}

fn tempo(samples: &[f32], rate: f64) -> Option<Tempo> {
    // Rises in the spectrum, all of it and the bass alone.
    let low = (200.0 * WINDOW as f64 / rate) as usize;
    let (mut envelope, mut bass) = (Vec::new(), Vec::new());
    let mut before = vec![0.0f32; WINDOW / 2];
    spectra(samples, WINDOW, HOP, |magnitudes| {
        let (mut all, mut lows) = (0.0, 0.0);
        for (bin, (&m, old)) in magnitudes.iter().zip(before.iter_mut()).enumerate() {
            let level = (1.0 + m).ln();
            let rise = (level - *old).max(0.0);
            all += rise;
            if bin <= low {
                lows += rise;
            }
            *old = level;
        }
        // The first window has nothing to have risen from.
        let first = envelope.is_empty();
        envelope.push(if first { 0.0 } else { all });
        bass.push(if first { 0.0 } else { lows });
    });
    let fps = rate / HOP as f64;
    let longest = (60.0 * fps / SLOWEST).ceil() as usize;
    // Too short to tell.
    if envelope.len() < longest * 8 {
        return None;
    }
    // Only what stands out of its surroundings counts as an onset.
    let around = (fps / 2.0) as usize;
    let mut sums = vec![0.0f64];
    for &v in &envelope {
        sums.push(sums[sums.len() - 1] + f64::from(v));
    }
    let onsets: Vec<f32> = (0..envelope.len())
        .map(|i| {
            let from = i.saturating_sub(around);
            let to = (i + around + 1).min(envelope.len());
            let mean = (sums[to] - sums[from]) / (to - from) as f64;
            (envelope[i] - mean as f32).max(0.0)
        })
        .collect();
    let like = |lag: usize| -> f64 {
        onsets[lag..]
            .iter()
            .zip(&onsets)
            .map(|(a, b)| f64::from(a * b))
            .sum::<f64>()
            / (onsets.len() - lag) as f64
    };
    let energy = like(0);
    if energy <= 1e-6 {
        return None;
    }
    let shortest = (60.0 * fps / FASTEST) as usize;
    // Each lag with its neighbours, so a beat between two steps is not split.
    let near = |lag: usize| like(lag - 1) + like(lag) + like(lag + 1);
    let score = |lag: usize| {
        let bpm = 60.0 * fps / lag as f64;
        let likely = (-0.5 * (bpm / 120.0).log2().powi(2) / 0.8f64.powi(2)).exp();
        (near(lag) + 0.5 * near(2 * lag)) * likely
    };
    let lag = (shortest..=longest).max_by(|&a, &b| score(a).total_cmp(&score(b)))?;
    let repeats = near(lag) / energy;
    // Then the exact period and phase: the comb that gathers the most.
    let rough = 60.0 * fps / lag as f64;
    let spread: Vec<f32> = (0..onsets.len())
        .map(|i| {
            let at = |j: usize| onsets.get(j).copied().unwrap_or(0.0);
            0.25 * at(i.saturating_sub(1)) + 0.5 * at(i) + 0.25 * at(i + 1)
        })
        .collect();
    let mut best = (0.0, rough, 0.0);
    for step in -120..=120 {
        let bpm = rough * (1.0 + f64::from(step) * 0.00025);
        let period = 60.0 * fps / bpm;
        for phase in 0..period.ceil() as usize {
            let found = on_beats(&spread, period, phase as f64);
            if found > best.0 {
                best = (found, bpm, phase as f64);
            }
        }
    }
    let (on, bpm, phase) = best;
    let mean = spread.iter().map(|&v| f64::from(v)).sum::<f64>() / spread.len() as f64;
    let contrast = on / mean.max(1e-9);
    // A steady sound ripples a little and regularly; a beat rises far more than that.
    if on < MIN_ONSET || repeats < 0.2 || contrast < 2.5 {
        return None;
    }
    let period = 60.0 * fps / bpm;
    // The beat of the bar with the most going on in the bass.
    let bar = period * BEATS_PER_BAR as f64;
    let first = (0..BEATS_PER_BAR)
        .max_by(|&a, &b| {
            let weight = |k: usize| on_beats(&bass, bar, phase + k as f64 * period);
            weight(a).total_cmp(&weight(b))
        })
        .unwrap_or(0);
    let seconds = ((phase + first as f64 * period) * HOP as f64 + LAG as f64) / rate;
    let bar_seconds = 240.0 / bpm;
    Some(Tempo {
        bpm,
        downbeat: seconds % bar_seconds,
        confidence: repeats.min((contrast - 1.0) / 5.0).clamp(0.0, 1.0),
    })
}

/// The key profiles of Krumhansl and Kessler.
const MAJOR: [f64; 12] = [
    6.35, 2.23, 3.48, 2.33, 4.38, 4.09, 2.52, 5.19, 2.39, 3.66, 2.29, 2.88,
];
const MINOR: [f64; 12] = [
    6.33, 2.68, 3.52, 5.38, 2.60, 3.53, 2.54, 4.75, 3.98, 2.69, 3.34, 3.17,
];

fn correlation(a: &[f64; 12], b: &[f64; 12]) -> f64 {
    let mean = |x: &[f64; 12]| x.iter().sum::<f64>() / 12.0;
    let (ma, mb) = (mean(a), mean(b));
    let (mut ab, mut aa, mut bb) = (0.0, 0.0, 0.0);
    for i in 0..12 {
        let (x, y) = (a[i] - ma, b[i] - mb);
        ab += x * y;
        aa += x * x;
        bb += y * y;
    }
    ab / (aa * bb).sqrt().max(1e-12)
}

fn key(samples: &[f32], rate: f64) -> Option<u8> {
    const SIZE: usize = 8192;
    let mut chroma = [0.0f64; 12];
    spectra(samples, SIZE, SIZE / 2, |magnitudes| {
        for bin in 1..magnitudes.len() - 1 {
            let (l, m, r) = (magnitudes[bin - 1], magnitudes[bin], magnitudes[bin + 1]);
            // Peaks only, so noise and the skirts of a note do not vote.
            if m <= l || m < r || m < 1.0 {
                continue;
            }
            let shift = f64::from(0.5 * (l - r) / (l - 2.0 * m + r));
            let hz = (bin as f64 + shift) * rate / SIZE as f64;
            if !(80.0..2000.0).contains(&hz) {
                continue;
            }
            // Semitones above C.
            let note = 12.0 * (hz / 261.625_565).log2();
            chroma[(note.round() as i64).rem_euclid(12) as usize] += f64::from(m);
        }
    });
    let most = chroma.iter().copied().fold(0.0, f64::max);
    // One or two notes are not a key.
    if chroma.iter().filter(|&&c| c > most * 0.1).count() < 3 {
        return None;
    }
    let (fit, key) = (0..24u8)
        .map(|key| {
            let profile = if key < 12 { &MAJOR } else { &MINOR };
            let turned = std::array::from_fn(|i| profile[(i + 12 - usize::from(key % 12)) % 12]);
            (correlation(&chroma, &turned), key)
        })
        .max_by(|a, b| a.0.total_cmp(&b.0))?;
    (fit > 0.6).then_some(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    const AT: u32 = 48_000;

    /// A chord with a click on every beat and a thump on every bar.
    fn song(bpm: f64, first: f64, notes: &[f64], seconds: f64) -> Vec<f32> {
        let mut seed = 7u32;
        (0..(seconds * f64::from(AT)) as usize)
            .flat_map(|i| {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                // Percussion is noise, and favours no note.
                let noise = f64::from(seed >> 16) / 65_536.0 - 0.5;
                let t = i as f64 / f64::from(AT);
                let tone = |hz: f64| (std::f64::consts::TAU * hz * t).sin();
                let mut s: f64 = notes.iter().map(|&n| 0.06 * tone(n)).sum();
                if t >= first && (t - first) % (60.0 / bpm) < 0.03 {
                    s += 0.6 * noise;
                }
                if t >= first && (t - first) % (240.0 / bpm) < 0.08 {
                    s += 0.4 * tone(70.0);
                }
                [s as f32, s as f32]
            })
            .collect()
    }

    fn analyse(samples: &[f32]) -> Analysis {
        let mut analyzer = Analyzer::new(AT);
        samples.chunks(1920).for_each(|c| analyzer.push(c));
        analyzer.finish()
    }

    #[test]
    fn finds_the_tempo_the_first_downbeat_and_the_key() {
        // A minor, E minor over a slower beat, C major.
        let cases = [
            (128.0, 0.2, [220.0, 261.63, 329.63], 21),
            (96.0, 1.1, [164.81, 196.0, 246.94], 16),
            (122.0, 0.35, [261.63, 329.63, 392.0], 0),
        ];
        for (bpm, first, notes, key) in cases {
            let found = analyse(&song(bpm, first, &notes, 40.0));
            assert!((found.bpm.unwrap() - bpm).abs() < 0.3, "{found:?}");
            let bar = 240.0 / bpm;
            let off = (found.downbeat.unwrap() - first).rem_euclid(bar);
            assert!(off.min(bar - off) < 0.03, "{bpm}: {found:?}");
            assert!(found.confidence > 0.5, "{found:?}");
            assert_eq!(found.key, Some(key), "{bpm}");
            assert!((found.end - 40.0).abs() < 0.01);
        }
    }

    #[test]
    fn leaves_blank_what_cannot_be_told() {
        // One steady tone, then noise, then nothing.
        let tone = analyse(&song(120.0, 99.0, &[440.0], 20.0));
        assert_eq!((tone.bpm, tone.key), (None, None), "{tone:?}");
        let mut seed = 1u32;
        let noise: Vec<f32> = (0..AT * 40)
            .map(|_| {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (seed >> 16) as f32 / 65_536.0 - 0.5
            })
            .collect();
        let noise = analyse(&noise);
        assert_eq!((noise.bpm, noise.key), (None, None), "{noise:?}");
        let silent = analyse(&vec![0.0; AT as usize * 20]);
        assert_eq!(silent, Analysis::default());
    }
}
