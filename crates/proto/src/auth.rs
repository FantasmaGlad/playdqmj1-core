use crate::codec::{Reader, Writer};
use crate::error::ProtoError;
use crate::identity::{
    CHALLENGE_NONCE_LEN, CLIENT_NONCE_LEN, KEY_ID_LEN, KeyId, MAX_NICKNAME_LEN, Nickname,
    PUBLIC_KEY_LEN, SIGNATURE_LEN, SignatureAlgorithm, read_nickname, verify_pow, write_nickname,
};
use crate::server_name::{MAX_SERVER_NAME_FIELD_LEN, ServerName, write_server_name};

const AUTH_DOMAIN: &[u8] = b"playdqmj1-auth-v2";
const VERSION_LEN: usize = 6;
const MAX_CLAIMS_LEN: usize =
    1 + KEY_ID_LEN + PUBLIC_KEY_LEN + CLIENT_NONCE_LEN + 8 + 1 + MAX_NICKNAME_LEN + VERSION_LEN + 4;

pub(crate) const MAX_AUTH_LEN: usize = MAX_CLAIMS_LEN + SIGNATURE_LEN;
pub const AUTH_TRANSCRIPT_MAX_LEN: usize =
    AUTH_DOMAIN.len() + MAX_SERVER_NAME_FIELD_LEN + CHALLENGE_NONCE_LEN + 8 + MAX_CLAIMS_LEN;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Version {
    pub major: u16,
    pub minor: u16,
    pub patch: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AuthClaims {
    pub alg: SignatureAlgorithm,
    pub key_id: KeyId,
    pub public_key: [u8; PUBLIC_KEY_LEN],
    pub client_nonce: [u8; CLIENT_NONCE_LEN],
    pub pow_nonce: u64,
    pub nickname: Nickname,
    pub client_version: Version,
    pub capabilities: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClientAuth {
    pub claims: AuthClaims,
    pub signature: [u8; SIGNATURE_LEN],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AuthChallenge {
    pub nonce: [u8; CHALLENGE_NONCE_LEN],
    pub expires_at_ms: u64,
    pub pow_difficulty: u8,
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

pub trait SignatureVerifier {
    fn verify(
        &self,
        alg: SignatureAlgorithm,
        public_key: &[u8; PUBLIC_KEY_LEN],
        message: &[u8],
        signature: &[u8; SIGNATURE_LEN],
    ) -> bool;
}

pub fn build_auth_transcript(
    server_name: &ServerName,
    challenge_nonce: &[u8; CHALLENGE_NONCE_LEN],
    expires_at_ms: u64,
    claims: &AuthClaims,
) -> Result<AuthTranscript, ProtoError> {
    let mut bytes = [0u8; AUTH_TRANSCRIPT_MAX_LEN];
    let mut w = Writer::new(&mut bytes);
    w.write_slice(AUTH_DOMAIN)?;
    write_server_name(&mut w, server_name)?;
    w.write_slice(challenge_nonce)?;
    w.write_u64(expires_at_ms)?;
    write_claims(&mut w, claims)?;
    let len = w.written();
    Ok(AuthTranscript { bytes, len })
}

pub fn verify_client_auth<V: SignatureVerifier>(
    server_name: &ServerName,
    challenge: &AuthChallenge,
    now_ms: u64,
    auth: &ClientAuth,
    verifier: &V,
) -> Result<(), ProtoError> {
    let AuthChallenge {
        nonce,
        expires_at_ms,
        pow_difficulty,
    } = challenge;
    if now_ms >= *expires_at_ms {
        return Err(ProtoError::ChallengeExpired {
            expires_at_ms: *expires_at_ms,
            now_ms,
        });
    }
    let claims = &auth.claims;
    if KeyId::derive(claims.alg, &claims.public_key) != claims.key_id {
        return Err(ProtoError::KeyIdMismatch);
    }
    verify_pow(
        nonce,
        &claims.client_nonce,
        claims.pow_nonce,
        *pow_difficulty,
    )?;
    let transcript = build_auth_transcript(server_name, nonce, *expires_at_ms, claims)?;
    if verifier.verify(
        claims.alg,
        &claims.public_key,
        transcript.as_bytes(),
        &auth.signature,
    ) {
        Ok(())
    } else {
        Err(ProtoError::SignatureRejected)
    }
}

pub(crate) fn write_auth(w: &mut Writer<'_>, auth: &ClientAuth) -> Result<(), ProtoError> {
    write_claims(w, &auth.claims)?;
    w.write_slice(&auth.signature)
}

pub(crate) fn read_auth(r: &mut Reader<'_>) -> Result<ClientAuth, ProtoError> {
    Ok(ClientAuth {
        claims: read_claims(r)?,
        signature: r.read_array()?,
    })
}

fn write_claims(w: &mut Writer<'_>, claims: &AuthClaims) -> Result<(), ProtoError> {
    w.write_u8(claims.alg.as_u8())?;
    w.write_slice(claims.key_id.as_bytes())?;
    w.write_slice(&claims.public_key)?;
    w.write_slice(&claims.client_nonce)?;
    w.write_u64(claims.pow_nonce)?;
    write_nickname(w, &claims.nickname)?;
    write_version(w, claims.client_version)?;
    w.write_u32(claims.capabilities)
}

fn read_claims(r: &mut Reader<'_>) -> Result<AuthClaims, ProtoError> {
    Ok(AuthClaims {
        alg: SignatureAlgorithm::from_raw(r.read_u8()?)?,
        key_id: KeyId(r.read_array()?),
        public_key: r.read_array()?,
        client_nonce: r.read_array()?,
        pow_nonce: r.read_u64()?,
        nickname: read_nickname(r)?,
        client_version: read_version(r)?,
        capabilities: r.read_u32()?,
    })
}

pub(crate) fn write_version(w: &mut Writer<'_>, version: Version) -> Result<(), ProtoError> {
    w.write_u16(version.major)?;
    w.write_u16(version.minor)?;
    w.write_u16(version.patch)
}

pub(crate) fn read_version(r: &mut Reader<'_>) -> Result<Version, ProtoError> {
    Ok(Version {
        major: r.read_u16()?,
        minor: r.read_u16()?,
        patch: r.read_u16()?,
    })
}
