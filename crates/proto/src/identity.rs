use sha2::{Digest, Sha256};

use crate::codec::{Reader, Writer};
use crate::coded::coded_enum;
use crate::error::ProtoError;
use crate::marks::is_mark;

pub const KEY_ID_LEN: usize = 16;
pub const PUBLIC_KEY_LEN: usize = 32;
pub const SIGNATURE_LEN: usize = 64;
pub const CHALLENGE_NONCE_LEN: usize = 32;
pub const CLIENT_NONCE_LEN: usize = 16;
pub const MAX_NICKNAME_LEN: usize = 16;
pub const ROOM_CODE_LEN: usize = 6;
pub const MAX_POW_DIFFICULTY: u8 = 32;
pub const ALG_MASK_ED25519: u8 = 1 << 0;

const KEY_ID_DOMAIN: &[u8] = b"playdqmj1-keyid-v1";
const POW_DOMAIN: &[u8] = b"playdqmj1-pow-v1";
const ROOM_ALPHABET: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

coded_enum! {
    SignatureAlgorithm: u8, as_u8, InvalidAlgorithm {
        Ed25519 = 1,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct KeyId(pub [u8; KEY_ID_LEN]);

impl KeyId {
    pub fn derive(alg: SignatureAlgorithm, public_key: &[u8; PUBLIC_KEY_LEN]) -> Self {
        let mut h = Sha256::new();
        h.update(KEY_ID_DOMAIN);
        h.update([alg.as_u8()]);
        h.update(public_key);
        let digest: [u8; 32] = h.finalize().into();
        let mut out = [0u8; KEY_ID_LEN];
        out.copy_from_slice(&digest[..KEY_ID_LEN]);
        Self(out)
    }

    pub const fn as_bytes(&self) -> &[u8; KEY_ID_LEN] {
        &self.0
    }
}

const fn is_hidden(character: char) -> bool {
    matches!(
        character,
        '\u{00AD}'
            | '\u{034F}'
            | '\u{061C}'
            | '\u{115F}'..='\u{1160}'
            | '\u{17B4}'..='\u{17B5}'
            | '\u{180B}'..='\u{180F}'
            | '\u{200B}'..='\u{200F}'
            | '\u{2028}'..='\u{202E}'
            | '\u{2060}'..='\u{206F}'
            | '\u{2800}'
            | '\u{3164}'
            | '\u{E000}'..='\u{F8FF}'
            | '\u{FE00}'..='\u{FE0F}'
            | '\u{FEFF}'
            | '\u{FFA0}'
            | '\u{FFF0}'..='\u{FFFB}'
            | '\u{13441}'..='\u{13442}'
            | '\u{1BCA0}'..='\u{1BCA3}'
            | '\u{1D159}'
            | '\u{1D173}'..='\u{1D17A}'
            | '\u{E0000}'..='\u{E0FFF}'
            | '\u{F0000}'..='\u{10FFFF}'
    )
}

const fn is_blank(character: char) -> bool {
    matches!(
        character,
        ' ' | '\u{00A0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200A}' | '\u{202F}' | '\u{205F}' | '\u{3000}'
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Nickname {
    len: u8,
    bytes: [u8; MAX_NICKNAME_LEN],
}

impl Nickname {
    pub fn parse(raw: &[u8]) -> Result<Self, ProtoError> {
        if raw.is_empty() || raw.len() > MAX_NICKNAME_LEN {
            return Err(ProtoError::InvalidNickname);
        }
        let text = core::str::from_utf8(raw).map_err(|_| ProtoError::InvalidNickname)?;
        let is_readable = !text.starts_with(|c| is_blank(c) || is_mark(c))
            && !text.ends_with(is_blank)
            && !text.contains(|c: char| c.is_control() || is_hidden(c));
        if !is_readable {
            return Err(ProtoError::InvalidNickname);
        }
        let mut bytes = [0u8; MAX_NICKNAME_LEN];
        bytes[..raw.len()].copy_from_slice(raw);
        let len = u8::try_from(raw.len()).map_err(|_| ProtoError::InvalidNickname)?;
        Ok(Self { len, bytes })
    }

    pub fn from_str_checked(name: &str) -> Result<Self, ProtoError> {
        Self::parse(name.as_bytes())
    }

    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes[..usize::from(self.len)]
    }

    pub fn as_str(&self) -> &str {
        core::str::from_utf8(self.as_bytes()).unwrap_or("")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct RoomCode([u8; ROOM_CODE_LEN]);

impl RoomCode {
    pub fn parse(raw: [u8; ROOM_CODE_LEN]) -> Result<Self, ProtoError> {
        for &byte in &raw {
            if !ROOM_ALPHABET.contains(&byte) {
                return Err(ProtoError::InvalidRoomCode);
            }
        }
        Ok(Self(raw))
    }

    pub fn from_u32_entropy(mut entropy: u32) -> Self {
        let mut raw = [0u8; ROOM_CODE_LEN];
        for slot in &mut raw {
            let idx = (entropy & 0x1F) as usize;
            *slot = ROOM_ALPHABET[idx];
            entropy >>= 5;
        }
        Self(raw)
    }

    pub const fn as_bytes(&self) -> &[u8; ROOM_CODE_LEN] {
        &self.0
    }

    pub fn as_str(&self) -> &str {
        core::str::from_utf8(&self.0).unwrap_or("")
    }
}

pub fn pow_digest(
    challenge_nonce: &[u8; CHALLENGE_NONCE_LEN],
    client_nonce: &[u8; CLIENT_NONCE_LEN],
    pow_nonce: u64,
) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(POW_DOMAIN);
    h.update(challenge_nonce);
    h.update(client_nonce);
    h.update(pow_nonce.to_le_bytes());
    h.finalize().into()
}

pub fn leading_zero_bits(digest: &[u8; 32]) -> u8 {
    let mut bits = 0u32;
    for &byte in digest {
        bits += byte.leading_zeros();
        if byte != 0 {
            break;
        }
    }
    u8::try_from(bits).unwrap_or(u8::MAX)
}

pub fn verify_pow(
    challenge_nonce: &[u8; CHALLENGE_NONCE_LEN],
    client_nonce: &[u8; CLIENT_NONCE_LEN],
    pow_nonce: u64,
    difficulty: u8,
) -> Result<(), ProtoError> {
    if difficulty > MAX_POW_DIFFICULTY {
        return Err(ProtoError::InvalidPowDifficulty(difficulty));
    }
    let digest = pow_digest(challenge_nonce, client_nonce, pow_nonce);
    let actual = leading_zero_bits(&digest);
    if actual < difficulty {
        return Err(ProtoError::InsufficientProofOfWork {
            required: difficulty,
            actual,
        });
    }
    Ok(())
}

pub fn solve_pow(
    challenge_nonce: &[u8; CHALLENGE_NONCE_LEN],
    client_nonce: &[u8; CLIENT_NONCE_LEN],
    difficulty: u8,
    max_iters: u64,
) -> Option<u64> {
    if difficulty > MAX_POW_DIFFICULTY {
        return None;
    }
    for nonce in 0..max_iters {
        let digest = pow_digest(challenge_nonce, client_nonce, nonce);
        if leading_zero_bits(&digest) >= difficulty {
            return Some(nonce);
        }
    }
    None
}

pub(crate) fn write_nickname(w: &mut Writer<'_>, nick: &Nickname) -> Result<(), ProtoError> {
    w.write_u8(nick.len)?;
    w.write_slice(nick.as_bytes())
}

pub(crate) fn read_nickname(r: &mut Reader<'_>) -> Result<Nickname, ProtoError> {
    let len = usize::from(r.read_u8()?);
    Nickname::parse(r.read_slice(len)?)
}
