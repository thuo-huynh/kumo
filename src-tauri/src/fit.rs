//! Moves lyrics from the recording they were timed on to another one of the same song: a
//! music video has its own opening, and often a scene in the middle (ADR-0031).
//!
//! Both are turned into a row of 32-bit prints, one every 16 ms, that say how the sound moves
//! between neighbouring bands of pitch (after Haitsma and Kalker, "A Highly Robust Audio
//! Fingerprinting System", 2002). Where the same recording plays, about nine bits in ten agree;
//! anywhere else, half of them do.

use realfft::num_complex::Complex;
use realfft::{RealFftPlanner, RealToComplex};
use std::sync::Arc;

use crate::lyrics::Line;

/// Seconds from one print to the next.
const HOP: f64 = 0.016;
/// Seconds of sound in one print.
const WINDOW: f64 = 0.34;
/// The sound is brought down to about this many samples per second.
const RATE: f64 = 12_000.0;
const SIZE: usize = 4096;
const BANDS: usize = 33;
/// In Hz: the voice and most instruments, and little of what codecs throw away.
const LOW: f64 = 300.0;
const HIGH: f64 = 2000.0;
/// Below this a print is of silence, and silence is like any other.
const SILENT: f32 = 1e-4;

/// Prints compared at once: 6 seconds, every 2.
const SPAN: usize = 375;
const STEP: usize = 125;
/// Every third print is enough to find a place; all of them judge it.
const COARSE: usize = 3;
/// Share of differing bits below which two places sound alike. Chance gives 0.5.
const ALIKE: f32 = 0.36;
const PLAUSIBLE: f32 = 0.40;
/// Places kept for one span, and shifts kept for the whole song.
const PLACES: usize = 8;
const SHIFTS: usize = 40;
/// What going over to another shift costs, in differing bits of whole spans.
const SWITCH: f32 = 0.5;
/// Prints compared from the start of a line, and the share of lines that has to be found.
const LINE: usize = 250;
const SURE: f32 = 0.85;
/// Fewer lines than this, or less than half of them, do not make a song.
const LEAST: usize = 4;

/// A recording as prints; 0 where it is silent.
#[derive(Default, Clone)]
pub struct Prints(Vec<u32>);

pub struct Printer {
    /// Frames averaged into one sample.
    every: usize,
    rate: f64,
    fft: Arc<dyn RealToComplex<f32>>,
    shape: Vec<f32>,
    edges: Vec<usize>,
    input: Vec<f32>,
    output: Vec<Complex<f32>>,
    sum: f32,
    summed: usize,
    /// Samples not yet done with, and the place of the first in the whole.
    waiting: Vec<f32>,
    from: usize,
    before: Option<[f32; BANDS]>,
    found: Vec<u32>,
}

impl Printer {
    /// For sound of `rate` frames per second.
    pub fn new(rate: u32) -> Self {
        let every = (f64::from(rate) / RATE).round().max(1.0) as usize;
        let rate = f64::from(rate) / every as f64;
        let fft = RealFftPlanner::<f32>::new().plan_fft_forward(SIZE);
        let long = ((WINDOW * rate).round() as usize).min(SIZE);
        let shape = (0..long)
            .map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / long as f32).cos())
            .collect();
        let edges = (0..=BANDS)
            .map(|band| {
                let hz = LOW * (HIGH / LOW).powf(band as f64 / BANDS as f64);
                ((hz * SIZE as f64 / rate).round() as usize).min(SIZE / 2)
            })
            .collect();
        Self {
            every,
            rate,
            shape,
            edges,
            input: fft.make_input_vec(),
            output: fft.make_output_vec(),
            fft,
            sum: 0.0,
            summed: 0,
            waiting: Vec::new(),
            from: 0,
            before: None,
            found: Vec::new(),
        }
    }

    /// Stereo interleaved.
    pub fn push(&mut self, frames: &[f32]) {
        for frame in frames.chunks_exact(2) {
            self.sum += frame[0] + frame[1];
            self.summed += 1;
            // The mean lets nothing through that would fold onto the bands.
            if self.summed == self.every {
                self.waiting.push(self.sum / (2 * self.every) as f32);
                (self.sum, self.summed) = (0.0, 0);
            }
        }
        loop {
            let at = (self.found.len() as f64 * HOP * self.rate).round() as usize;
            let start = at - self.from;
            if start + self.shape.len() > self.waiting.len() {
                // What lies before the next print is not needed again.
                self.waiting.drain(..start.min(self.waiting.len()));
                self.from = at.min(self.from + start);
                return;
            }
            self.print(start);
        }
    }

    fn print(&mut self, start: usize) {
        self.input.fill(0.0);
        let sound = &self.waiting[start..start + self.shape.len()];
        for ((to, from), shape) in self.input.iter_mut().zip(sound).zip(&self.shape) {
            *to = from * shape;
        }
        // The lengths are the plan's own, so it cannot fail.
        let _ = self.fft.process(&mut self.input, &mut self.output);
        let mut bands = [0.0f32; BANDS];
        for (band, energy) in bands.iter_mut().enumerate() {
            let bins = self.edges[band]..self.edges[band + 1].max(self.edges[band] + 1);
            *energy = self.output[bins].iter().map(|c| c.norm_sqr()).sum();
        }
        let loud = bands.iter().sum::<f32>() > SILENT;
        let mut print = 0;
        if let (true, Some(before)) = (loud, &self.before) {
            for bit in 0..BANDS - 1 {
                let rise = (bands[bit] - bands[bit + 1]) - (before[bit] - before[bit + 1]);
                print |= u32::from(rise > 0.0) << bit;
            }
        }
        self.before = Some(bands);
        self.found.push(print);
    }

    pub fn finish(self) -> Prints {
        Prints(self.found)
    }
}

/// Share of bits that differ between `song[at..at + len]` and the video `shift` later.
fn apart(song: &[u32], video: &[u32], at: usize, shift: i64, len: usize, every: usize) -> f32 {
    let from = at as i64 + shift;
    if from < 0 || from as usize + len > video.len() || at + len > song.len() {
        return 0.5;
    }
    let (ours, theirs) = (&song[at..at + len], &video[from as usize..][..len]);
    let bits: u32 = ours
        .iter()
        .zip(theirs)
        .step_by(every)
        .map(|(a, b)| (a ^ b).count_ones())
        .sum();
    bits as f32 / (len.div_ceil(every) * 32) as f32
}

/// The best places in the video for one span of the song, as shifts.
fn places(song: &[u32], video: &[u32], at: usize) -> Vec<(f32, i64)> {
    let last = video.len().saturating_sub(SPAN);
    let mut found: Vec<(f32, i64)> = (0..=last)
        .map(|to| to as i64 - at as i64)
        .map(|shift| (apart(song, video, at, shift, SPAN, COARSE), shift))
        .filter(|(apart, _)| *apart < PLAUSIBLE)
        .collect();
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut best: Vec<(f32, i64)> = Vec::new();
    for place in found {
        if best.iter().all(|b| (b.1 - place.1).abs() > 4) {
            best.push(place);
            if best.len() == PLACES {
                break;
            }
        }
    }
    best
}

/// The shifts that several spans agree on, or one span is sure of.
fn shifts(all: &[Vec<(f32, i64)>]) -> Vec<i64> {
    let mut found: Vec<(f32, i64)> = all.iter().flatten().copied().collect();
    found.sort_by_key(|(_, shift)| *shift);
    let mut groups: Vec<Vec<(f32, i64)>> = Vec::new();
    for place in found {
        match groups.last_mut() {
            Some(group) if place.1 - group[group.len() - 1].1 <= 2 => group.push(place),
            _ => groups.push(vec![place]),
        }
    }
    let mut weighed: Vec<(f32, i64)> = groups
        .into_iter()
        .filter_map(|group| {
            let weight = group.iter().map(|(apart, _)| 0.5 - apart).sum();
            let best = group.into_iter().min_by(|a, b| a.0.total_cmp(&b.0))?;
            Some((weight, best.1))
        })
        .collect();
    weighed.sort_by(|a, b| b.0.total_cmp(&a.0));
    weighed.truncate(SHIFTS);
    weighed.into_iter().map(|(_, shift)| shift).collect()
}

/// A stretch of the song and how much later the video plays it, in seconds.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Piece {
    from: f64,
    to: f64,
    later: f64,
}

/// The way through all spans that keeps to one shift unless another is clearly better.
fn path(costs: &[Vec<f32>]) -> Vec<usize> {
    let states = costs.first().map_or(0, Vec::len);
    let mut total = vec![0.0f32; states];
    let mut back: Vec<Vec<usize>> = Vec::new();
    for costs in costs {
        let best = (0..states)
            .min_by(|&a, &b| total[a].total_cmp(&total[b]))
            .unwrap_or(0);
        let from: Vec<usize> = (0..states)
            .map(|s| {
                if total[best] + SWITCH < total[s] {
                    best
                } else {
                    s
                }
            })
            .collect();
        total = (0..states)
            .map(|s| {
                let moved = if from[s] == s { 0.0 } else { SWITCH };
                total[from[s]] + moved + costs[s]
            })
            .collect();
        back.push(from);
    }
    let mut state = (0..states)
        .min_by(|&a, &b| total[a].total_cmp(&total[b]))
        .unwrap_or(0);
    let mut way = vec![0; costs.len()];
    for (at, from) in back.iter().enumerate().rev() {
        way[at] = state;
        state = from[state];
    }
    way
}

/// Where the song goes from the shift `a` to `b` within prints `from..to`: the last print
/// before, and the first one after. `None` when the video would have to run backwards.
fn seam(
    song: &[u32],
    video: &[u32],
    (a, b): (i64, i64),
    (from, to): (usize, usize),
) -> Option<(usize, usize)> {
    // What the video leaves out when it plays the rest sooner.
    let gone = (a - b).max(0) as usize;
    let differ = |at: usize, shift: i64| {
        let theirs = usize::try_from(at as i64 + shift)
            .ok()
            .and_then(|i| video.get(i));
        theirs.map_or(16, |v| (song[at] ^ v).count_ones())
    };
    if from + gone > to {
        return None;
    }
    let mut now: u32 = (from + gone..to).map(|at| differ(at, b)).sum();
    let mut best = (now, from);
    for cut in from..to - gone {
        now = now + differ(cut, a) - differ(cut + gone, b);
        if now < best.0 {
            best = (now, cut + 1);
        }
    }
    Some((best.1, best.1 + gone))
}

fn align(song: &[u32], video: &[u32]) -> Option<Vec<Piece>> {
    if song.len() < SPAN || video.len() < SPAN {
        return None;
    }
    let spans: Vec<usize> = (0..=song.len() - SPAN)
        .step_by(STEP)
        .filter(|&at| {
            let silent = song[at..at + SPAN].iter().filter(|p| **p == 0).count();
            silent < SPAN / 3
        })
        .collect();
    let all: Vec<_> = spans.iter().map(|&at| places(song, video, at)).collect();
    let shifts = shifts(&all);
    if shifts.is_empty() {
        return None;
    }
    let near = |at: usize, shift: i64| {
        (shift - 1..=shift + 1)
            .map(|s| apart(song, video, at, s, SPAN, 1))
            .fold(0.5, f32::min)
    };
    let costs: Vec<Vec<f32>> = spans
        .iter()
        .map(|&at| shifts.iter().map(|&s| near(at, s).min(PLAUSIBLE)).collect())
        .collect();
    // Only spans that were found say where the song is.
    let known: Vec<(usize, i64)> = path(&costs)
        .into_iter()
        .enumerate()
        .filter(|(span, state)| costs[*span][*state] < ALIKE)
        .map(|(span, state)| (spans[span], shifts[state]))
        .collect();
    let seconds = |prints: usize| prints as f64 * HOP;
    // A print hears a little of what follows it, and goes over when half of it does.
    let edge = |print: usize| seconds(print) + WINDOW / 2.0;
    let mut pieces = Vec::new();
    let mut from = f64::NEG_INFINITY;
    for pair in known.windows(2) {
        let ((before, a), (after, b)) = (pair[0], pair[1]);
        if a == b {
            continue;
        }
        let (last, first) = seam(song, video, (a, b), (before, after + SPAN))?;
        pieces.push(Piece {
            from,
            to: edge(last),
            later: a as f64 * HOP,
        });
        from = edge(first);
    }
    pieces.push(Piece {
        from,
        to: f64::INFINITY,
        later: known.last()?.1 as f64 * HOP,
    });
    Some(pieces)
}

/// `lines` at the times the video sings them, or `None` when that is not sure. Lines that the
/// video leaves out are left out.
pub fn fit(lines: &[Line], song: &Prints, video: &Prints) -> Option<Vec<Line>> {
    let pieces = align(&song.0, &video.0)?;
    let end = video.0.len() as f64 * HOP;
    let place = |ms: i64| {
        let at = ms as f64 / 1000.0;
        let piece = pieces.iter().find(|p| p.from <= at && at < p.to)?;
        let there = at + piece.later;
        (0.0..end).contains(&there).then_some((there, piece.later))
    };
    let (mut sung, mut placed, mut heard) = (0, 0, 0);
    let mut fitted = Vec::new();
    for line in lines {
        let says = !line.text.trim().is_empty();
        sung += usize::from(says);
        let Some((there, later)) = place(line.time_ms) else {
            continue;
        };
        if says {
            placed += 1;
            // The last line can be closer to the end than that.
            let at = ((line.time_ms.max(0) as f64 / 1000.0 / HOP) as usize)
                .min(song.0.len().saturating_sub(LINE));
            let shift = (later / HOP).round() as i64;
            let apart = (shift - 1..=shift + 1)
                .map(|s| apart(&song.0, &video.0, at, s, LINE, 1))
                .fold(0.5, f32::min);
            heard += usize::from(apart < ALIKE);
        }
        let time_ms = (there * 1000.0).round() as i64;
        let mut line = line.clone();
        let mut last = time_ms;
        for word in &mut line.words {
            // A word past the seam moves on its own, and never before the one it follows.
            let at = place(word.time_ms).map_or(last, |(at, _)| (at * 1000.0).round() as i64);
            last = last.max(at);
            word.time_ms = last;
        }
        line.time_ms = time_ms;
        fitted.push(line);
    }
    let sure = placed >= LEAST && placed * 2 >= sung && heard as f32 >= SURE * placed as f32;
    tracing::info!(
        "lyrics fitted in {} pieces: {heard} of {placed} lines heard, {sung} sung",
        pieces.len()
    );
    fitted.sort_by_key(|l| l.time_ms);
    sure.then_some(fitted)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lyrics::{parse_lrc, stamp};

    const LONG: f64 = 60.0;

    /// Made-up music: every fifth of a second three notes with overtones, chosen by `seed`,
    /// at any moment in it.
    fn sound(seed: u64, at: f64) -> f32 {
        let beat = (at / 0.2).floor();
        let into = at - beat * 0.2;
        let mut n = (seed << 32 | beat as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        let mut value = 0.0;
        for _ in 0..3 {
            n ^= n >> 29;
            n = n.wrapping_mul(0xbf58_476d_1ce4_e5b9);
            let hz = 110.0 * 2f64.powf(((n >> 40) % 40) as f64 / 12.0);
            for over in 1..6 {
                let phase = std::f64::consts::TAU * hz * f64::from(over) * at;
                value += phase.sin() / f64::from(over);
            }
        }
        (value * 0.08 * (-into * 6.0).exp()) as f32
    }

    /// The prints of what `play` sounds like, for `seconds`.
    fn prints(rate: u32, seconds: f64, play: impl Fn(f64) -> f32) -> Prints {
        let mut printer = Printer::new(rate);
        let frames: Vec<f32> = (0..(seconds * f64::from(rate)) as usize)
            .flat_map(|i| [play(i as f64 / f64::from(rate)); 2])
            .collect();
        for block in frames.chunks(1920) {
            printer.push(block);
        }
        printer.finish()
    }

    fn song() -> Prints {
        prints(24_000, LONG, |at| sound(1, at))
    }

    /// A line every four seconds, with a word half a second in.
    fn lines() -> Vec<Line> {
        let text: Vec<String> = (0..14)
            .map(|n| {
                let at = 1000 + n * 4000;
                format!("[{0}]<{0}>Line <{1}>{n}", stamp(at), stamp(at + 500))
            })
            .collect();
        parse_lrc(&text.join("\n"))
    }

    /// How far each line and word is from where `truth` puts it, at worst.
    fn worst(fitted: &[Line], truth: impl Fn(f64) -> f64) -> f64 {
        let off =
            |found: i64, meant: i64| (found as f64 / 1000.0 - truth(meant as f64 / 1000.0)).abs();
        fitted
            .iter()
            .map(|line| {
                let n: i64 = line.words[1].text.parse().unwrap();
                let meant = 1000 + n * 4000;
                off(line.time_ms, meant).max(off(line.words[1].time_ms, meant + 500))
            })
            .fold(0.0, f64::max)
    }

    #[test]
    fn a_longer_opening_moves_every_line() {
        // At another rate, quieter, and with another tune beneath it.
        let video = prints(22_050, LONG + 23.0, |at| {
            0.5 * sound(
                if at < 23.0 { 2 } else { 1 },
                if at < 23.0 { at } else { at - 23.0 },
            ) + 0.08 * sound(3, at)
        });
        let fitted = fit(&lines(), &song(), &video).unwrap();
        assert_eq!(fitted.len(), 14);
        let worst = worst(&fitted, |at| at + 23.0);
        assert!(worst < 0.03, "{worst}");
    }

    #[test]
    fn a_scene_in_the_middle_moves_what_follows_it() {
        let video = prints(24_000, LONG + 25.0, |at| match at {
            at if at < 10.0 => sound(2, at),
            at if at < 38.0 => sound(1, at - 10.0),
            at if at < 53.0 => sound(4, at),
            at => sound(1, at - 25.0),
        });
        let fitted = fit(&lines(), &song(), &video).unwrap();
        assert_eq!(fitted.len(), 14);
        let worst = worst(&fitted, |at| if at < 28.0 { at + 10.0 } else { at + 25.0 });
        assert!(worst < 0.03, "{worst}");
    }

    #[test]
    fn lines_that_the_video_leaves_out_are_not_shown() {
        // Without seconds 20 to 32, that is without the lines at 21, 25 and 29.
        let video = prints(24_000, LONG - 12.0, |at| {
            sound(1, if at < 20.0 { at } else { at + 12.0 })
        });
        let fitted = fit(&lines(), &song(), &video).unwrap();
        assert_eq!(fitted.len(), 11);
        let worst = worst(&fitted, |at| if at < 20.0 { at } else { at - 12.0 });
        assert!(worst < 0.03, "{worst}");
    }

    #[test]
    fn another_song_or_another_speed_is_not_sure() {
        let song = song();
        let other = prints(24_000, LONG + 5.0, |at| sound(7, at));
        assert_eq!(fit(&lines(), &song, &other), None);
        let faster = prints(24_000, LONG / 1.06, |at| sound(1, at * 1.06));
        assert_eq!(fit(&lines(), &song, &faster), None);
        // Half of the lines over music that is not the song's.
        let half = prints(24_000, LONG, |at| sound(if at < 30.0 { 1 } else { 5 }, at));
        assert_eq!(fit(&lines(), &song, &half), None);
        let silence = prints(24_000, LONG, |_| 0.0);
        assert_eq!(fit(&lines(), &song, &silence), None);
        assert_eq!(fit(&lines(), &silence, &silence), None);
        assert_eq!(fit(&lines(), &Prints::default(), &song), None);
    }
}
