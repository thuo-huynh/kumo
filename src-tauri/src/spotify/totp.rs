//! The one-time code (RFC 6238, HMAC-SHA1) Spotify's web player signs its token request with.

use sha1::{Digest, Sha1};

const BLOCK: usize = 64;

/// Base32 without padding; `None` when it holds anything else.
fn base32(text: &str) -> Option<Vec<u8>> {
    let (mut buffer, mut bits, mut out) = (0_u32, 0, Vec::new());
    for c in text.trim_end_matches('=').bytes() {
        let value = match c {
            b'A'..=b'Z' => c - b'A',
            b'2'..=b'7' => c - b'2' + 26,
            _ => return None,
        };
        buffer = (buffer << 5) | u32::from(value);
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            out.push((buffer >> bits) as u8);
        }
    }
    (!out.is_empty()).then_some(out)
}

fn hmac_sha1(key: &[u8], data: &[u8]) -> Vec<u8> {
    let mut block = [0_u8; BLOCK];
    if key.len() > BLOCK {
        let digest = Sha1::digest(key);
        block[..digest.len()].copy_from_slice(&digest);
    } else {
        block[..key.len()].copy_from_slice(key);
    }
    let keyed = |pad: u8, data: &[u8]| {
        let mut hash = Sha1::new();
        hash.update(block.map(|b| b ^ pad));
        hash.update(data);
        hash.finalize().to_vec()
    };
    keyed(0x5c, &keyed(0x36, data))
}

/// Six digits for the half minute `seconds` falls in. `None` for a secret that is not one.
pub fn code(secret: &str, seconds: u64) -> Option<String> {
    let mac = hmac_sha1(&base32(secret)?, &(seconds / 30).to_be_bytes());
    let at = usize::from(mac.last()? & 0x0f);
    let word = u32::from_be_bytes(mac.get(at..at + 4)?.try_into().ok()?) & 0x7fff_ffff;
    Some(format!("{:06}", word % 1_000_000))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gives_the_codes_of_the_rfc() {
        // "12345678901234567890", RFC 6238 appendix B, its last six digits.
        let secret = "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ";
        for (seconds, wanted) in [
            (59, "287082"),
            (1_111_111_109, "081804"),
            (1_111_111_111, "050471"),
            (1_234_567_890, "005924"),
            (2_000_000_000, "279037"),
        ] {
            assert_eq!(code(secret, seconds).as_deref(), Some(wanted));
        }
        for bad in ["", "abc", "1890"] {
            assert!(code(bad, 59).is_none());
        }
    }
}
