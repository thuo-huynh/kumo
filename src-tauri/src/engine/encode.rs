//! Float frames as the bytes an exclusive-mode device takes.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Encoding {
    F32,
    /// 24 valid bits at the top of 32.
    I24In32,
    I24,
    I16,
}

/// Replaces `out` with `samples` in the given encoding, little-endian.
pub fn encode(samples: &[f32], encoding: Encoding, out: &mut Vec<u8>) {
    out.clear();
    // The largest 24-bit value; `as` would otherwise let 1.0 wrap.
    let i24 = |s: f32| (s.clamp(-1.0, 1.0) * 8_388_607.0).round() as i32;
    for &sample in samples {
        match encoding {
            Encoding::F32 => out.extend_from_slice(&sample.to_le_bytes()),
            Encoding::I24In32 => out.extend_from_slice(&(i24(sample) << 8).to_le_bytes()),
            Encoding::I24 => out.extend_from_slice(&i24(sample).to_le_bytes()[..3]),
            Encoding::I16 => out.extend_from_slice(
                &((sample.clamp(-1.0, 1.0) * f32::from(i16::MAX)).round() as i16).to_le_bytes(),
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_scale_does_not_wrap_in_any_encoding() {
        let mut out = Vec::new();
        encode(&[1.5, -1.0], Encoding::I16, &mut out);
        assert_eq!(out, [0xff, 0x7f, 0x01, 0x80]);
        encode(&[1.0], Encoding::I24, &mut out);
        assert_eq!(out, [0xff, 0xff, 0x7f]);
        encode(&[1.0], Encoding::I24In32, &mut out);
        assert_eq!(out, [0x00, 0xff, 0xff, 0x7f]);
        encode(&[0.5], Encoding::F32, &mut out);
        assert_eq!(out, 0.5f32.to_le_bytes());
    }
}
