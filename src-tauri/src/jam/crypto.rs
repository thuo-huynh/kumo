//! The room's keys, all from the invite code. Messages are sealed with ChaCha20-Poly1305;
//! the host also signs its own, so that a guest, who has the room key too, cannot pose as
//! the host.

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use ring::aead::{Aad, LessSafeKey, Nonce, UnboundKey, CHACHA20_POLY1305, NONCE_LEN};
use ring::hkdf;
use ring::signature::{Ed25519KeyPair, KeyPair, UnparsedPublicKey, ED25519};

use crate::error::{AppError, Code, Result};
use crate::remote::random;

const PREFIX: &str = "KJ1-";
pub const LINK: &str = "kumo://jam/";
const SIGNATURE: usize = 64;

fn internal() -> AppError {
    AppError::new(Code::Internal, "Could not set up encryption")
}

pub struct Invite {
    key: [u8; 32],
    /// The host's public signing key.
    pub host: [u8; 32],
}

pub struct Signer(Ed25519KeyPair);

impl Invite {
    pub fn create() -> Result<(Self, Signer)> {
        let seed = random::<32>()?;
        let pair = Ed25519KeyPair::from_seed_unchecked(&seed).map_err(|_| internal())?;
        let host = pair
            .public_key()
            .as_ref()
            .try_into()
            .map_err(|_| internal())?;
        let invite = Self {
            key: random()?,
            host,
        };
        Ok((invite, Signer(pair)))
    }

    pub fn code(&self) -> String {
        let bytes = [self.key, self.host].concat();
        format!("{PREFIX}{}", URL_SAFE_NO_PAD.encode(bytes))
    }

    /// Takes the code or the `kumo://jam/` link.
    pub fn parse(text: &str) -> Result<Self> {
        let invalid = || AppError::new(Code::InvalidInput, "Not a Jam invite");
        let text = text.trim();
        let code = text.strip_prefix(LINK).unwrap_or(text);
        let bytes = code
            .strip_prefix(PREFIX)
            .and_then(|c| URL_SAFE_NO_PAD.decode(c).ok())
            .filter(|b| b.len() == 64)
            .ok_or_else(invalid)?;
        Ok(Self {
            key: bytes[..32].try_into().map_err(|_| invalid())?,
            host: bytes[32..].try_into().map_err(|_| invalid())?,
        })
    }
}

pub fn random_id() -> Result<String> {
    Ok(URL_SAFE_NO_PAD.encode(random::<12>()?))
}

struct Length(usize);

impl hkdf::KeyType for Length {
    fn len(&self) -> usize {
        self.0
    }
}

pub struct Room {
    /// Guest to host.
    pub up: String,
    /// Host to guests.
    pub down: String,
    up_key: LessSafeKey,
    down_key: LessSafeKey,
}

impl Room {
    pub fn new(invite: &Invite) -> Result<Self> {
        let secret = hkdf::Salt::new(hkdf::HKDF_SHA256, b"kumo-jam-v1").extract(&invite.key);
        let derive = |label: &str, out: &mut [u8]| {
            secret
                .expand(&[label.as_bytes()], Length(out.len()))
                .and_then(|okm| okm.fill(out))
                .map_err(|_| internal())
        };
        let key = |label| {
            let mut bytes = [0; 32];
            derive(label, &mut bytes)?;
            UnboundKey::new(&CHACHA20_POLY1305, &bytes)
                .map(LessSafeKey::new)
                .map_err(|_| internal())
        };
        // Random to anyone without the key, so the broker cannot tell which app or room.
        let mut topic = [0; 16];
        derive("topic", &mut topic)?;
        let topic = URL_SAFE_NO_PAD.encode(topic);
        Ok(Self {
            up: format!("k/{topic}/u"),
            down: format!("k/{topic}/d"),
            up_key: key("up")?,
            down_key: key("down")?,
        })
    }

    fn seal(key: &LessSafeKey, topic: &str, plain: &[u8]) -> Result<Vec<u8>> {
        let nonce = random::<NONCE_LEN>()?;
        let mut data = plain.to_vec();
        key.seal_in_place_append_tag(
            Nonce::assume_unique_for_key(nonce),
            Aad::from(topic.as_bytes()),
            &mut data,
        )
        .map_err(|_| internal())?;
        Ok([nonce.as_slice(), &data].concat())
    }

    fn open(key: &LessSafeKey, topic: &str, sealed: &[u8]) -> Option<Vec<u8>> {
        if sealed.len() < NONCE_LEN {
            return None;
        }
        let (nonce, data) = sealed.split_at(NONCE_LEN);
        let mut data = data.to_vec();
        let plain = key
            .open_in_place(
                Nonce::try_assume_unique_for_key(nonce).ok()?,
                Aad::from(topic.as_bytes()),
                &mut data,
            )
            .ok()?;
        Some(plain.to_vec())
    }

    pub fn seal_up(&self, plain: &[u8]) -> Result<Vec<u8>> {
        Self::seal(&self.up_key, &self.up, plain)
    }

    pub fn open_up(&self, sealed: &[u8]) -> Option<Vec<u8>> {
        Self::open(&self.up_key, &self.up, sealed)
    }

    pub fn seal_down(&self, signer: &Signer, plain: &[u8]) -> Result<Vec<u8>> {
        let signature = signer.0.sign(&[self.down.as_bytes(), plain].concat());
        Self::seal(
            &self.down_key,
            &self.down,
            &[signature.as_ref(), plain].concat(),
        )
    }

    /// Only what the holder of `host`'s private key signed.
    pub fn open_down(&self, host: &[u8], sealed: &[u8]) -> Option<Vec<u8>> {
        let signed = Self::open(&self.down_key, &self.down, sealed)?;
        if signed.len() < SIGNATURE {
            return None;
        }
        let (signature, plain) = signed.split_at(SIGNATURE);
        UnparsedPublicKey::new(&ED25519, host)
            .verify(&[self.down.as_bytes(), plain].concat(), signature)
            .ok()?;
        Some(plain.to_vec())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_code_or_link_gives_the_same_room_and_junk_is_refused() {
        let (invite, _) = Invite::create().unwrap();
        let room = Room::new(&invite).unwrap();
        for text in [invite.code(), format!(" {LINK}{} ", invite.code())] {
            let parsed = Invite::parse(&text).unwrap();
            assert_eq!(Room::new(&parsed).unwrap().up, room.up);
            assert_eq!(parsed.host, invite.host);
        }
        for junk in ["", "KJ1-", "KJ1-abc", "hello", "kumo://jam/"] {
            assert!(Invite::parse(junk).is_err(), "{junk}");
        }
    }

    #[test]
    fn a_message_opens_only_on_its_topic_with_the_right_key_and_signer() {
        let (invite, signer) = Invite::create().unwrap();
        let room = Room::new(&invite).unwrap();
        let other = Room::new(&Invite::create().unwrap().0).unwrap();
        let up = room.seal_up(b"add").unwrap();
        assert_eq!(room.open_up(&up).unwrap(), b"add");
        assert!(other.open_up(&up).is_none());
        let mut tampered = up.clone();
        *tampered.last_mut().unwrap() ^= 1;
        assert!(room.open_up(&tampered).is_none());
        assert!(room.open_up(b"short").is_none());

        let down = room.seal_down(&signer, b"state").unwrap();
        assert_eq!(room.open_down(&invite.host, &down).unwrap(), b"state");
        // A guest has the room key, but not the host's signing key.
        let (_, impostor) = Invite::create().unwrap();
        let forged = room.seal_down(&impostor, b"state").unwrap();
        assert!(room.open_down(&invite.host, &forged).is_none());
    }
}
