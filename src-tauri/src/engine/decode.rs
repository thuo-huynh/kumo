//! One pass over a stream, from a position to the end, as stereo frames at its own rate.
//! WebM-Opus and M4A-AAC, which are what YouTube serves.

use std::io::{self, Read, Seek, SeekFrom};

use symphonia::core::codecs::audio::well_known::{CODEC_ID_AAC, CODEC_ID_MP3, CODEC_ID_OPUS};
use symphonia::core::codecs::audio::{AudioCodecParameters, AudioDecoder, AudioDecoderOptions};
use symphonia::core::codecs::registry::RegisterableAudioDecoder;
use symphonia::core::errors::Error;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo, TrackType};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::units::{Time, TimeBase, Timestamp};
use symphonia_adapter_libopus::OpusDecoder;

use super::media::{Cancel, Media};
use crate::error::{AppError, Code, Result};

/// Decoded before the wanted position, so the decoder has settled when it arrives.
const PREROLL: f64 = 0.1;
/// How far before the wanted position the container is asked to seek. WebM seeking can
/// land a whole cue after the request, so an overshoot is retried further back.
const MARGINS: [f64; 3] = [1.0, 11.0, 31.0];
/// Frames of encoder delay at the start of AAC-LC without an edit list that says.
const AAC_PRIMING: u64 = 1024;
/// The end of the file searched for Opus end padding.
const TAIL: u64 = 8192;

pub struct Decode {
    format: Box<dyn FormatReader>,
    decoder: Box<dyn AudioDecoder>,
    track: u32,
    time_base: TimeBase,
    pub rate: u32,
    pub duration: Option<f64>,
    /// Added to the packet times of a stream entered partway.
    offset: f64,
    /// Frames before this position are thrown away.
    start: f64,
    /// AAC priming frames, which come before time zero.
    priming: u64,
    webm_opus: bool,
    interleaved: Vec<f32>,
    stereo: Vec<f32>,
}

fn unreadable(error: impl std::fmt::Display) -> AppError {
    AppError::new(Code::Stream, format!("Unreadable audio: {error}"))
}

fn probe(media: &Media, cancel: &Cancel, cut: Option<&Cut>) -> Result<Box<dyn FormatReader>> {
    let mut reader = media.reader(cancel.clone());
    if let Some(cut) = cut {
        reader = reader.skipping(cut.from, cut.to);
    }
    let stream = MediaSourceStream::new(Box::new(reader), Default::default());
    symphonia::default::get_probe()
        .probe(
            &Hint::new(),
            stream,
            FormatOptions::default(),
            MetadataOptions::default(),
        )
        .map_err(unreadable)
}

fn decoder(params: &AudioCodecParameters) -> Result<Box<dyn AudioDecoder>> {
    let options = AudioDecoderOptions::default();
    // The only place the Opus decoder is chosen (ADR-0006).
    if params.codec == CODEC_ID_OPUS {
        OpusDecoder::try_registry_new(params, &options)
    } else {
        symphonia::default::get_codecs().make_audio_decoder(params, &options)
    }
    .map_err(unreadable)
}

fn be(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0, |n, &b| n << 8 | u64::from(b))
}

/// Where the audio starts, from the first edit that is not empty (`elst`).
fn edit_start(head: &[u8]) -> Option<u64> {
    let at = head.windows(4).position(|w| w == b"elst")? + 4;
    let version = *head.get(at)?;
    let count = be(head.get(at + 4..at + 8)?) as usize;
    let wide = if version == 0 { 4 } else { 8 };
    (0..count.min(8)).find_map(|entry| {
        let from = at + 8 + entry * (2 * wide + 4) + wide;
        let time = be(head.get(from..from + wide)?);
        // All ones is -1: an empty edit.
        (time >> (8 * wide - 1) == 0).then_some(time)
    })
}

/// The nanoseconds of the `DiscardPadding` in the last block of a WebM file, given the
/// file's end. It counts only when the file, or an element after the clusters, follows.
fn discard_padding(tail: &[u8]) -> Option<u64> {
    const AFTER: [&[u8]; 6] = [
        &[0x1c, 0x53, 0xbb, 0x6b], // Cues
        &[0x12, 0x54, 0xc3, 0x67], // Tags
        &[0x10, 0x43, 0xa7, 0x70], // Chapters
        &[0x11, 0x4d, 0x9b, 0x74], // SeekHead
        &[0x1f, 0x43, 0xb6, 0x75], // Cluster
        &[0xec],                   // Void
    ];
    (0..tail.len()).rev().find_map(|at| {
        let rest = &tail[at..];
        let [0x75, 0xa2, size, ..] = rest else {
            return None;
        };
        let length = usize::from(size.checked_sub(0x80)?);
        if !(1..=8).contains(&length) {
            return None;
        }
        let value = rest.get(3..3 + length)?;
        let after = &rest[3 + length..];
        let ends = after.is_empty() || AFTER.iter().any(|id| after.starts_with(id));
        // Signed; only padding at the end is ever written, and never a second of it.
        let nanos = be(value);
        (ends && value[0] < 0x80 && nanos < 1_000_000_000).then_some(nanos)
    })
}

/// Bytes of a DASH M4A to leave out, so that reading starts at a later fragment.
#[derive(Debug, PartialEq)]
struct Cut {
    from: u64,
    to: u64,
    /// When that fragment starts. symphonia counts from the first one it reads.
    seconds: f64,
}

/// The cut to the last fragment that starts at or before `at` seconds, from the `sidx`
/// box of the headers.
fn fragment_at(head: &[u8], at: f64) -> Option<Cut> {
    if head.get(4..8)? != b"ftyp" {
        return None;
    }
    let mut offset = 0usize;
    let (sidx, end) = loop {
        let header = head.get(offset..offset + 8)?;
        let size = be(&header[..4]) as usize;
        if size < 8 {
            return None;
        }
        match &header[4..] {
            b"sidx" => break (head.get(offset + 8..offset + size)?, offset + size),
            b"moof" | b"mdat" => return None,
            _ => offset += size,
        }
    };
    let timescale = be(sidx.get(8..12)?) as f64;
    let wide = if *sidx.first()? == 0 { 4 } else { 8 };
    let earliest = be(sidx.get(12..12 + wide)?);
    let first = end as u64 + be(sidx.get(12 + wide..12 + 2 * wide)?);
    let count = be(sidx.get(14 + 2 * wide..16 + 2 * wide)?) as usize;
    let mut entries = sidx.get(16 + 2 * wide..)?.chunks_exact(12).take(count);
    if timescale <= 0.0 {
        return None;
    }
    let (mut time, mut position) = (earliest, first);
    let mut cut = Cut {
        from: first,
        to: first,
        seconds: 0.0,
    };
    for entry in &mut entries {
        if time as f64 / timescale > at {
            break;
        }
        (cut.to, cut.seconds) = (position, (time - earliest) as f64 / timescale);
        let size = be(&entry[..4]);
        // The top bit points at another index, which DASH audio does not use.
        if size >> 31 != 0 {
            return None;
        }
        position += size;
        time += be(&entry[4..8]);
    }
    Some(cut)
}

/// Bytes read to recognise MP3 frames.
const WINDOW: u64 = 8192;
/// Frames in a row that must agree.
const AGREE: usize = 6;

/// A layer 3 frame of a file with one bitrate.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Mp3 {
    kbps: u32,
    rate: u32,
    /// Samples in each frame.
    samples: u32,
    mono: bool,
}

impl Mp3 {
    /// The frame that starts here, and its bytes.
    fn at(bytes: &[u8]) -> Option<(Self, usize)> {
        let &[0xff, version, rates, mode, ..] = bytes else {
            return None;
        };
        let halved = match version & 0xfe {
            0xfa => 0,
            0xf2 => 1,
            0xe2 => 2,
            _ => return None,
        };
        const FULL: [u32; 14] = [
            32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320,
        ];
        const HALF: [u32; 14] = [8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160];
        let table = if halved == 0 { FULL } else { HALF };
        let kbps = *table.get(usize::from(rates >> 4).checked_sub(1)?)?;
        let rate = [44_100, 48_000, 32_000].get(usize::from(rates >> 2 & 3))? >> halved;
        let frame = Self {
            kbps,
            rate,
            samples: if halved == 0 { 1152 } else { 576 },
            mono: mode >> 6 == 3,
        };
        Some((frame, frame.bytes() as usize + usize::from(rates >> 1 & 1)))
    }

    /// Bytes of one frame on average.
    fn bytes(&self) -> f64 {
        f64::from(self.samples / 8 * self.kbps * 1000) / f64::from(self.rate)
    }

    /// Where the first run of frames of one bitrate starts.
    fn find(bytes: &[u8], like: Option<Self>) -> Option<(Self, usize)> {
        (0..bytes.len()).find_map(|start| {
            let (frame, _) = Self::at(&bytes[start..])?;
            if like.is_some_and(|like| like != frame) {
                return None;
            }
            let mut next = start;
            for _ in 0..AGREE {
                let (other, size) = Self::at(bytes.get(next..)?)?;
                if other != frame {
                    return None;
                }
                next += size;
            }
            Some((frame, start))
        })
    }
}

/// The cut to the frame of an MP3 that starts at or before `at` seconds, when all of it has
/// one bitrate. symphonia would read the whole file up to there.
fn frame_at(media: &Media, cancel: &Cancel, at: f64) -> io::Result<Option<Cut>> {
    let mut reader = media.reader(cancel.clone());
    let mut read = |from: u64, len: u64| -> io::Result<Vec<u8>> {
        reader.seek(SeekFrom::Start(from))?;
        let mut bytes = Vec::new();
        reader.by_ref().take(len).read_to_end(&mut bytes)?;
        Ok(bytes)
    };
    let head = read(0, 10)?;
    let tags = match head[..] {
        [b'I', b'D', b'3', _, _, flags, a, b, c, d] => {
            let size = [a, b, c, d]
                .iter()
                .fold(0, |n, &x| n << 7 | u64::from(x & 0x7f));
            10 + size + if flags & 0x10 != 0 { 10 } else { 0 }
        }
        [0xff, ..] => 0,
        _ => return Ok(None),
    };
    let first = read(tags, WINDOW)?;
    let Some((frame, start)) = Mp3::find(&first, None) else {
        return Ok(None);
    };
    let first = &first[start..];
    let (_, size) = Mp3::at(first).unwrap_or((frame, 0));
    let note = &first[..size.min(first.len()).min(200)];
    let has = |name: &[u8]| note.windows(4).any(|w| w == name);
    // These say that the bitrate varies.
    if has(b"Xing") || has(b"VBRI") {
        return Ok(None);
    }
    // This one is not sound, and symphonia does not count it.
    let from = tags + start as u64 + if has(b"Info") { size as u64 } else { 0 };
    let count = (at.max(0.0) * f64::from(frame.rate) / f64::from(frame.samples)).floor();
    // A padded frame is a byte longer, so it may start a byte or so to either side.
    let near = from + (count * frame.bytes()) as u64;
    let near = near.saturating_sub(4).max(from);
    let there = read(near, WINDOW)?;
    Ok(Mp3::find(&there, Some(frame))
        .filter(|(_, found)| *found <= 8)
        .map(|(_, found)| Cut {
            from,
            to: near + found as u64,
            seconds: count * f64::from(frame.samples) / f64::from(frame.rate),
        }))
}

impl Decode {
    /// Blocks while the headers, and then the wanted position, are fetched.
    pub fn open(media: &Media, cancel: &Cancel, at: f64) -> Result<Self> {
        let mut cut = if at > 0.0 {
            let head = media.head(cancel).map_err(unreadable)?;
            fragment_at(&head, at - PREROLL)
        } else {
            None
        };
        // A fragmented file is entered at the right fragment; anything else is asked
        // to seek.
        let mut format = probe(media, cancel, cut.as_ref())?;
        let track = format
            .default_track(TrackType::Audio)
            .ok_or_else(|| unreadable("no audio track"))?
            .clone();
        let params = track
            .codec_params
            .as_ref()
            .and_then(|p| p.audio())
            .ok_or_else(|| unreadable("no codec parameters"))?;
        let rate = params
            .sample_rate
            .ok_or_else(|| unreadable("no sample rate"))?;
        let time_base = track.time_base.ok_or_else(|| unreadable("no time base"))?;
        let seconds = |base: Option<TimeBase>, length| {
            Some(base?.calc_duration(length?)?.as_secs_f64()).filter(|s| *s > 0.0)
        };
        let duration = seconds(Some(time_base), track.duration).or_else(|| {
            let info = format.media_info();
            seconds(info.time_base, info.duration)
        });
        if at > 0.0 && params.codec == CODEC_ID_MP3 {
            // Earlier than wanted: a frame may need what the ones before it hold.
            cut = frame_at(media, cancel, at - MARGINS[0]).map_err(unreadable)?;
            if cut.is_some() {
                format = probe(media, cancel, cut.as_ref())?;
            }
        }
        if at > 0.0 && cut.is_none() {
            let seeked = MARGINS.iter().any(|margin| {
                let Some(time) = Time::try_from_secs_f64((at - margin).max(0.0)) else {
                    return false;
                };
                let to = SeekTo::Time {
                    time,
                    track_id: Some(track.id),
                };
                format.seek(SeekMode::Accurate, to).is_ok_and(|seeked| {
                    time_base
                        .calc_time(seeked.actual_ts)
                        .is_some_and(|t| t.as_secs_f64() <= at)
                })
            });
            // No luck: read from the start and throw away.
            if !seeked {
                format = probe(media, cancel, None)?;
            }
        }
        let priming = if params.codec == CODEC_ID_AAC {
            let head = media.head(cancel).map_err(unreadable)?;
            edit_start(&head).unwrap_or(AAC_PRIMING)
        } else {
            0
        };
        let duration = duration.map(|d| (d - priming as f64 / f64::from(rate)).max(0.0));
        Ok(Self {
            priming,
            webm_opus: params.codec == CODEC_ID_OPUS,
            decoder: decoder(params)?,
            format,
            track: track.id,
            time_base,
            rate,
            duration,
            offset: cut.map_or(0.0, |c| c.seconds),
            start: at,
            interleaved: Vec::new(),
            stereo: Vec::new(),
        })
    }

    fn seconds(&self, ts: Timestamp) -> f64 {
        self.time_base
            .calc_time(ts)
            .map_or(0.0, |t| t.as_secs_f64())
            + self.offset
            - self.priming as f64 / f64::from(self.rate)
    }

    /// Frames at the end that the encoder added and the decoder gave out all the same.
    pub fn end_padding(&self, media: &Media, cancel: &Cancel) -> usize {
        if !self.webm_opus {
            return 0;
        }
        let tail = || -> io::Result<Vec<u8>> {
            let mut reader = media.reader(cancel.clone());
            let length = reader.seek(SeekFrom::End(0))?;
            reader.seek(SeekFrom::Start(length.saturating_sub(TAIL)))?;
            let mut tail = Vec::new();
            reader.read_to_end(&mut tail)?;
            Ok(tail)
        };
        let nanos = tail().ok().and_then(|t| discard_padding(&t)).unwrap_or(0);
        (nanos as f64 * f64::from(self.rate) / 1e9).round() as usize
    }

    /// The next stereo frames, interleaved; `None` at the end.
    pub fn next_block(&mut self) -> Result<Option<&[f32]>> {
        loop {
            let packet = match self.format.next_packet() {
                Ok(Some(packet)) => packet,
                Ok(None) => return Ok(None),
                // A file cut short ends where it is cut.
                Err(Error::IoError(e)) if e.kind() == io::ErrorKind::UnexpectedEof => {
                    return Ok(None)
                }
                Err(e) => return Err(unreadable(e)),
            };
            if packet.track_id != self.track {
                continue;
            }
            let begins = self.seconds(packet.pts);
            let length = self
                .time_base
                .calc_duration(packet.dur)
                .map_or(0.0, |t| t.as_secs_f64());
            if self.start > 0.0 && begins + length.max(0.06) <= self.start - PREROLL {
                continue;
            }
            let decoded = match self.decoder.decode(&packet) {
                Ok(decoded) => decoded,
                // One bad packet is a click, not the end of the song.
                Err(Error::DecodeError(e)) => {
                    tracing::warn!("skipped a bad audio packet: {e}");
                    continue;
                }
                Err(e) => return Err(unreadable(e)),
            };
            let channels = decoded.spec().channels().count().max(1);
            decoded.copy_to_vec_interleaved(&mut self.interleaved);
            let frames = self.interleaved.len() / channels;
            let drop = if self.start > 0.0 || self.priming > 0 {
                (((self.start - begins) * f64::from(self.rate))
                    .round()
                    .max(0.0) as usize)
                    .min(frames)
            } else {
                0
            };
            if drop == frames {
                continue;
            }
            self.stereo.clear();
            for frame in self.interleaved.chunks_exact(channels).skip(drop) {
                let right = frame[usize::from(channels > 1)];
                self.stereo.extend_from_slice(&[frame[0], right]);
            }
            return Ok(Some(&self.stereo));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{discard_padding, edit_start, fragment_at};

    #[test]
    fn reads_the_edit_list_and_the_end_padding() {
        let mut elst = b"....elst\0\0\0\0\0\0\0\x02".to_vec();
        // An empty edit, then the audio from sample 2112.
        elst.extend([0, 0, 0, 9, 0xff, 0xff, 0xff, 0xff, 0, 1, 0, 0]);
        elst.extend([0, 0, 0, 9, 0, 0, 0x08, 0x40, 0, 1, 0, 0]);
        assert_eq!(edit_start(&elst), Some(2112));
        assert_eq!(edit_start(b"no edits"), None);

        let padding = [0x75, 0xa2, 0x83, 0x0f, 0x42, 0x40];
        assert_eq!(discard_padding(&padding), Some(1_000_000));
        let with_cues = [&padding[..], &[0x1c, 0x53, 0xbb, 0x6b, 0x80]].concat();
        assert_eq!(discard_padding(&with_cues), Some(1_000_000));
        // The same bytes by chance in the middle of a block are not it.
        assert_eq!(discard_padding(&[&padding[..], &[1, 2, 3]].concat()), None);
    }

    #[test]
    fn a_head_without_an_index_is_not_cut() {
        assert_eq!(fragment_at(b"\x1a\x45\xdf\xa3 webm", 10.0), None);
        assert_eq!(fragment_at(b"\0\0\0\x08ftyp\0\0\0\x08mdat", 10.0), None);
        assert_eq!(fragment_at(b"\0\0\0\x08ftyp\0\0\0\x00", 10.0), None);
    }
}
