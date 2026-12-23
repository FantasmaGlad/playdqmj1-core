use core::fmt;

use playdqmj1_sim::{BattlePrng, BattleState, PrngState};
use sha2::{Digest, Sha256};

use crate::error::ProtoError;

pub const SEED_LEN: usize = 32;
pub const COMMITMENT_LEN: usize = 32;
pub const DIGEST_KEY_LEN: usize = 32;
pub const TURN_DIGEST_LEN: usize = 8;

const COMMITMENT_DOMAIN: &[u8] = b"playdqmj1-seed-v2";
const TURN_DOMAIN: &[u8] = b"playdqmj1-turn-v2";
const DIGEST_DOMAIN: &[u8] = b"playdqmj1-digest-v2";

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct DigestKey(pub [u8; DIGEST_KEY_LEN]);

impl fmt::Debug for DigestKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("DigestKey(..)")
    }
}

pub fn seed_commitment(match_id: u64, seed: &[u8; SEED_LEN]) -> [u8; COMMITMENT_LEN] {
    let mut h = Sha256::new();
    h.update(COMMITMENT_DOMAIN);
    h.update(match_id.to_le_bytes());
    h.update(seed);
    h.finalize().into()
}

pub fn verify_seed(
    match_id: u64,
    seed: &[u8; SEED_LEN],
    commitment: &[u8; COMMITMENT_LEN],
) -> Result<(), ProtoError> {
    if seed_commitment(match_id, seed) == *commitment {
        Ok(())
    } else {
        Err(ProtoError::SeedMismatch)
    }
}

pub fn turn_prng_words(match_id: u64, seed: &[u8; SEED_LEN], turn: u16) -> [u32; 2] {
    let mut h = Sha256::new();
    h.update(TURN_DOMAIN);
    h.update(seed);
    h.update(match_id.to_le_bytes());
    h.update(turn.to_le_bytes());
    let digest: [u8; 32] = h.finalize().into();
    let (words, _) = digest.as_chunks::<4>();
    [u32::from_le_bytes(words[0]), u32::from_le_bytes(words[1])]
}

pub fn seed_turn(state: &mut BattleState, match_id: u64, seed: &[u8; SEED_LEN]) {
    let [counter, value] = turn_prng_words(match_id, seed, state.turn());
    let synced = PrngState::new(counter, value);
    state.set_prng(BattlePrng::new(state.prng().solo, synced));
}

pub fn turn_digest(
    key: &DigestKey,
    match_id: u64,
    turn: u16,
    state_digest: u64,
) -> [u8; TURN_DIGEST_LEN] {
    let mut h = Sha256::new();
    h.update(DIGEST_DOMAIN);
    h.update(key.0);
    h.update(match_id.to_le_bytes());
    h.update(turn.to_le_bytes());
    h.update(state_digest.to_le_bytes());
    let digest: [u8; 32] = h.finalize().into();
    let (heads, _) = digest.as_chunks::<TURN_DIGEST_LEN>();
    heads[0]
}
