//! Where a beat-matched mix starts and how it goes, from the analysis of both Tracks.
//! When either beat is not sure, there is no plan and a plain crossfade is used.

use super::analysis::Analysis;

/// Below this the tempo is not trusted.
const SURE: f64 = 0.5;
/// How much the Track coming in may be sped up or slowed down.
const STRETCH: f64 = 0.08;
/// Bars in a phrase, and at most in a mix.
const PHRASE: f64 = 8.0;
/// Seconds of crossfade when there is no plan and the listener set none.
pub const FALLBACK: f64 = 6.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Plan {
    /// Seconds into the Track going out: the start of one of its bars.
    pub start: f64,
    /// Seconds both are heard.
    pub length: f64,
    /// Seconds skipped of the one coming in, to its first bar.
    pub skip: f64,
    /// Speed of the one coming in, so that the tempos are the same.
    pub tempo: f64,
}

pub fn plan(out: &Analysis, coming: &Analysis) -> Option<Plan> {
    let grid = |a: &Analysis| (a.confidence >= SURE).then_some((a.bpm?, a.downbeat?));
    let ((bpm, first), (next_bpm, next_first)) = (grid(out)?, grid(coming)?);
    let tempo = bpm / next_bpm;
    if (tempo - 1.0).abs() > STRETCH {
        return None;
    }
    let bar = 240.0 / bpm;
    // At most half of either Track.
    let most = (out.end.min(coming.end) / 2.0 / bar).floor();
    let bars = [PHRASE, 4.0, 2.0].into_iter().find(|&b| b <= most)?;
    let length = bars * bar;
    // The last bar the mix still fits after, or the start of its phrase when that
    // leaves little unheard.
    let last = ((out.end - first - length) / bar + 0.05).floor();
    let phrase = (last / PHRASE).floor() * PHRASE;
    let bars_in = if last - phrase <= PHRASE / 2.0 {
        phrase
    } else {
        last
    };
    (bars_in > 0.0).then_some(Plan {
        start: first + bars_in * bar,
        length,
        skip: next_first,
        tempo,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(bpm: f64, downbeat: f64, end: f64) -> Analysis {
        Analysis {
            bpm: Some(bpm),
            downbeat: Some(downbeat),
            confidence: 0.9,
            end,
            ..Analysis::default()
        }
    }

    #[test]
    fn mixes_whole_bars_from_a_phrase_and_refuses_what_it_is_unsure_of() {
        let out = track(120.0, 0.5, 200.0);
        let coming = track(124.0, 0.3, 180.0);
        let found = plan(&out, &coming).unwrap();
        // 2 s bars: 8 of them, starting on bar 88 = the eleventh phrase.
        assert_eq!((found.start, found.length, found.skip), (176.5, 16.0, 0.3));
        assert!((found.tempo - 120.0 / 124.0).abs() < 1e-9);
        assert_eq!(plan(&out, &track(140.0, 0.0, 180.0)), None);
        let unsure = Analysis {
            confidence: 0.3,
            ..coming
        };
        assert_eq!(plan(&out, &unsure), None);
        assert_eq!(plan(&out, &Analysis::default()), None);
        // Short Tracks get a shorter mix.
        assert_eq!(plan(&out, &track(120.0, 0.0, 20.0)).unwrap().length, 8.0);
    }
}
