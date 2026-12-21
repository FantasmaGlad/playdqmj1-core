use crate::error::ProtoError;
use sha2::{Digest, Sha256};

use crate::types::ClientAuth;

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
const AUTH_DOMAIN: &[u8] = b"playdqmj1-auth-v1";
const POW_DOMAIN: &[u8] = b"playdqmj1-pow-v1";
const ROOM_ALPHABET: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

pub const AUTH_TRANSCRIPT_MAX_LEN: usize = AUTH_DOMAIN.len()
    + 1
    + KEY_ID_LEN
    + CHALLENGE_NONCE_LEN
    + CLIENT_NONCE_LEN
    + 8
    + 1
    + MAX_NICKNAME_LEN;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum SignatureAlgorithm {
    Ed25519 = 1,
}

impl SignatureAlgorithm {
    pub const fn from_raw(raw: u8) -> Result<Self, ProtoError> {
        match raw {
            1 => Ok(Self::Ed25519),
            _ => Err(ProtoError::InvalidAlgorithm(raw)),
        }
    }

    pub const fn as_u8(self) -> u8 {
        self as u8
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
        if text.trim() != text || text.chars().any(char::is_control) {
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AuthTranscript {
    bytes: [u8; AUTH_TRANSCRIPT_MAX_LEN],
    len: usize,
}

impl AuthTranscript {
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes[..self.len]
    }
}

pub fn build_auth_transcript(
    alg: SignatureAlgorithm,
    key_id: KeyId,
    challenge_nonce: &[u8; CHALLENGE_NONCE_LEN],
    client_nonce: &[u8; CLIENT_NONCE_LEN],
    expires_at_s: u64,
    nickname: &Nickname,
) -> AuthTranscript {
    let mut buf = [0u8; AUTH_TRANSCRIPT_MAX_LEN];
    let mut pos = 0usize;
    let parts: [&[u8]; 7] = [
        AUTH_DOMAIN,
        &[alg.as_u8()],
        key_id.as_bytes(),
        challenge_nonce,
        client_nonce,
        &expires_at_s.to_le_bytes(),
        &[u8::try_from(nickname.as_bytes().len()).unwrap_or(0)],
    ];
    for part in parts {
        buf[pos..pos + part.len()].copy_from_slice(part);
        pos += part.len();
    }
    let nick = nickname.as_bytes();
    buf[pos..pos + nick.len()].copy_from_slice(nick);
    pos += nick.len();
    AuthTranscript {
        bytes: buf,
        len: pos,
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

pub trait SignatureVerifier {
    fn verify(
        &self,
        alg: SignatureAlgorithm,
        public_key: &[u8; PUBLIC_KEY_LEN],
        message: &[u8],
        signature: &[u8; SIGNATURE_LEN],
    ) -> bool;
}

pub fn verify_client_auth<V: SignatureVerifier>(
    challenge_nonce: &[u8; CHALLENGE_NONCE_LEN],
    expires_at_s: u64,
    pow_difficulty: u8,
    auth: &ClientAuth,
    verifier: &V,
) -> Result<(), ProtoError> {
    let expected_id = KeyId::derive(auth.alg, &auth.public_key);
    if expected_id != auth.key_id {
        return Err(ProtoError::KeyIdMismatch);
    }
    verify_pow(
        challenge_nonce,
        &auth.client_nonce,
        auth.pow_nonce,
        pow_difficulty,
    )?;
    let transcript = build_auth_transcript(
        auth.alg,
        auth.key_id,
        challenge_nonce,
        &auth.client_nonce,
        expires_at_s,
        &auth.nickname,
    );
    if !verifier.verify(
        auth.alg,
        &auth.public_key,
        transcript.as_bytes(),
        &auth.signature,
    ) {
        return Err(ProtoError::SignatureRejected);
    }
    Ok(())
}
