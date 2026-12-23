//! The fingerprint Shazam's servers read: the loudest points of the spectrum over time.
//! The sound cannot be made again from it. Written from the published description of the
//! format; see ADR 0022.

use realfft::RealFftPlanner;

pub const RATE: u32 = 16_000;
const WINDOW: usize = 2048;
const HOP: usize = 128;
const BINS: usize = WINDOW / 2 + 1;
/// How many windows of history a peak is compared with.
const HISTORY: usize = 256;
/// A peak is judged this many windows after it was heard, against what followed it too.
const JUDGED: usize = 46;
const NEIGHBOUR: usize = 49;
const FLOOR: f32 = 1.0 / 64.0;
/// Lower edges in Hz of the four bands kept, and the end of the last one.
const BANDS: [i32; 5] = [250, 520, 1450, 3500, 5501];

#[derive(Debug, Clone, Copy, PartialEq)]
struct Peak {
    window: u32,
    magnitude: u16,
    /// In 64ths of a bin.
    bin: u16,
}

pub struct Fingerprint {
    samples: usize,
    bands: [Vec<Peak>; 4],
}

type Spectrum = Box<[f32; BINS]>;

/// The last `HISTORY` spectra.
struct History {
    ring: Vec<Spectrum>,
    /// How many were ever added.
    count: usize,
}

impl History {
    fn new() -> Self {
        Self {
            ring: (0..HISTORY).map(|_| Box::new([0.0; BINS])).collect(),
            count: 0,
        }
    }

    fn push(&mut self, spectrum: Spectrum) {
        self.ring[self.count % HISTORY] = spectrum;
        self.count += 1;
    }

    /// The one added `ago` before the next.
    fn ago(&self, ago: usize) -> &[f32; BINS] {
        &self.ring[(self.count + HISTORY - ago) % HISTORY]
    }

    fn ago_mut(&mut self, ago: usize) -> &mut [f32; BINS] {
        let at = (self.count + HISTORY - ago) % HISTORY;
        &mut self.ring[at]
    }
}

/// Blurs a spectrum over its neighbours in pitch, and into the ones shortly before it.
fn spread(spectrum: &[f32; BINS], history: &mut History) {
    let mut wide = Box::new(*spectrum);
    for bin in 0..BINS - 2 {
        wide[bin] = wide[bin].max(wide[bin + 1]).max(wide[bin + 2]);
    }
    for bin in 0..BINS {
        let mut most = wide[bin];
        for ago in [1, 3, 6] {
            let earlier = &mut history.ago_mut(ago)[bin];
            most = most.max(*earlier);
            *earlier = most;
        }
    }
    history.push(wide);
}

fn level(power: f32) -> f32 {
    power.max(FLOOR).ln() * 1477.3 + 6144.0
}

/// Mono samples at `RATE`, -1 to 1.
pub fn fingerprint(samples: &[f32]) -> Fingerprint {
    let fft = RealFftPlanner::<f32>::new().plan_fft_forward(WINDOW);
    let hann: Vec<f32> = (1..=WINDOW)
        .map(|i| {
            let phase = std::f32::consts::TAU * i as f32 / (WINDOW + 1) as f32;
            0.5 * (1.0 - phase.cos())
        })
        .collect();
    let mut input = fft.make_input_vec();
    let mut output = fft.make_output_vec();
    let mut scratch = fft.make_scratch_vec();
    // As if silence came before the first sample.
    let mut heard = vec![0.0f32; WINDOW - HOP];
    heard.extend(samples.iter().map(|s| s.clamp(-1.0, 1.0) * 32_767.0));

    let mut sharp = History::new();
    let mut blurred = History::new();
    let mut found = Fingerprint {
        samples: samples.len(),
        bands: Default::default(),
    };
    for window in heard.windows(WINDOW).step_by(HOP) {
        for ((to, from), shape) in input.iter_mut().zip(window).zip(&hann) {
            *to = from * shape;
        }
        if fft
            .process_with_scratch(&mut input, &mut output, &mut scratch)
            .is_err()
        {
            break;
        }
        let mut spectrum = Box::new([0.0; BINS]);
        for (to, value) in spectrum.iter_mut().zip(&output) {
            *to = (value.norm_sqr() / 131_072.0).max(1e-10);
        }
        spread(&spectrum, &mut blurred);
        sharp.push(spectrum);
        if blurred.count >= JUDGED {
            peaks(&sharp, &blurred, &mut found.bands);
        }
    }
    found
}

fn peaks(sharp: &History, blurred: &History, bands: &mut [Vec<Peak>; 4]) {
    let judged = sharp.ago(JUDGED);
    let near = blurred.ago(NEIGHBOUR);
    let times = [53, 45]
        .into_iter()
        // Written as "windows ahead in the ring" where the format is described.
        .chain((165..=200).step_by(7).map(|ahead| HISTORY - ahead))
        .chain((214..=249).step_by(7).map(|ahead| HISTORY - ahead));
    let others: Vec<_> = times.map(|ago| blurred.ago(ago)).collect();
    for bin in 10..=1014usize {
        let power = judged[bin];
        if power < FLOOR || power < near[bin - 1] {
            continue;
        }
        let beside = [-10isize, -7, -4, -3, 1, 2, 5, 8]
            .into_iter()
            .map(|by| near[bin.saturating_add_signed(by)]);
        let around = others.iter().map(|spectrum| spectrum[bin - 1]);
        if beside.chain(around).any(|other| power <= other) {
            continue;
        }
        let (before, at, after) = (level(judged[bin - 1]), level(power), level(judged[bin + 1]));
        // Where between the bins the top really is.
        let curve = at * 2.0 - before - after;
        let shift = if curve > 0.0 {
            (after - before) * 32.0 / curve
        } else {
            0.0
        };
        let exact = (bin as f32 * 64.0 + shift) as u16;
        let hz = (f32::from(exact) * RATE as f32 / WINDOW as f32 / 64.0) as i32;
        let Some(band) = (0..4).find(|&b| (BANDS[b]..BANDS[b + 1]).contains(&hz)) else {
            continue;
        };
        bands[band].push(Peak {
            window: (blurred.count - JUDGED) as u32,
            magnitude: at as u16,
            bin: exact,
        });
    }
}

fn crc32(data: &[u8]) -> u32 {
    !data.iter().fold(!0u32, |crc, &byte| {
        (0..8).fold(crc ^ u32::from(byte), |c, _| {
            (c >> 1) ^ (0xedb8_8320 & (c & 1).wrapping_neg())
        })
    })
}

impl Fingerprint {
    /// Nothing worth asking about, such as silence.
    pub fn is_empty(&self) -> bool {
        self.bands.iter().all(Vec::is_empty)
    }

    pub fn millis(&self) -> u32 {
        (self.samples as u64 * 1000 / u64::from(RATE)) as u32
    }

    /// The bytes sent, little endian throughout.
    pub fn encode(&self) -> Vec<u8> {
        let mut body = Vec::new();
        for (id, band) in (0x6003_0040u32..).zip(&self.bands) {
            if band.is_empty() {
                continue;
            }
            let mut packed = Vec::new();
            let mut now = 0;
            for peak in band {
                // The step is one byte; a longer one is spelled out.
                if peak.window - now >= 255 {
                    packed.push(255);
                    packed.extend(peak.window.to_le_bytes());
                    now = peak.window;
                }
                packed.push((peak.window - now) as u8);
                packed.extend(peak.magnitude.to_le_bytes());
                packed.extend(peak.bin.to_le_bytes());
                now = peak.window;
            }
            body.extend(id.to_le_bytes());
            body.extend((packed.len() as u32).to_le_bytes());
            packed.resize(packed.len().next_multiple_of(4), 0);
            body.extend(packed);
        }
        let size = body.len() as u32 + 8;
        let header: [u32; 11] = [
            size,
            0x9411_9c00,
            0,
            0,
            0,
            3 << 27, // 16 kHz
            0,
            0,
            self.samples as u32 + RATE * 24 / 100,
            (15 << 19) + 0x4_0000,
            0x4000_0000,
        ];
        let mut checked: Vec<u8> = header.iter().flat_map(|n| n.to_le_bytes()).collect();
        checked.extend(size.to_le_bytes());
        checked.extend(body);
        let mut all = 0xcafe_2580u32.to_le_bytes().to_vec();
        all.extend(crc32(&checked).to_le_bytes());
        all.extend(checked);
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Notes that change every 0.4 s, which is what makes peaks.
    fn tune(seconds: usize) -> Vec<f32> {
        let notes = [440.0f32, 880.0, 1760.0, 660.0, 4000.0];
        (0..RATE as usize * seconds)
            .map(|i| {
                let note = notes[i / 6400 % notes.len()];
                let fade = 1.0 - (i % 6400) as f32 / 6400.0;
                (std::f32::consts::TAU * note * i as f32 / RATE as f32).sin() * 0.5 * fade
            })
            .collect()
    }

    #[test]
    fn a_tune_leaves_peaks_at_its_notes() {
        let found = fingerprint(&tune(5));
        assert!(!found.is_empty());
        assert_eq!(found.millis(), 5000);
        let hz: Vec<f32> = found.bands[0]
            .iter()
            .map(|p| f32::from(p.bin) * RATE as f32 / WINDOW as f32 / 64.0)
            .collect();
        assert!(hz.iter().any(|f| (f - 440.0).abs() < 4.0), "{hz:?}");
        for band in &found.bands {
            assert!(band.windows(2).all(|p| p[0].window <= p[1].window));
        }
    }

    #[test]
    fn silence_leaves_none() {
        assert!(fingerprint(&vec![0.0; 48_000]).is_empty());
        assert!(fingerprint(&[]).is_empty());
    }

    #[test]
    fn the_bytes_carry_their_size_and_checksum() {
        assert_eq!(crc32(b"123456789"), 0xcbf4_3926);
        let bytes = fingerprint(&tune(3)).encode();
        let word = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
        assert_eq!(word(0), 0xcafe_2580);
        assert_eq!(word(4), crc32(&bytes[8..]));
        assert_eq!(word(8) as usize, bytes.len() - 48);
        assert_eq!(word(48), 0x4000_0000);
        assert_eq!(bytes.len() % 4, 0);
    }

    #[test]
    fn a_long_gap_is_spelled_out() {
        let peak = |window| Peak {
            window,
            magnitude: 1,
            bin: 2,
        };
        let found = Fingerprint {
            samples: 0,
            bands: [vec![peak(3), peak(400)], vec![], vec![], vec![]],
        };
        let bytes = found.encode();
        // 56 of header, 8 of band; then 5 + (1 + 4) + 5.
        assert_eq!(&bytes[64..69], [3, 1, 0, 2, 0]);
        assert_eq!(&bytes[69..74], [255, 144, 1, 0, 0]);
        assert_eq!(&bytes[74..79], [0, 1, 0, 2, 0]);
    }
}
