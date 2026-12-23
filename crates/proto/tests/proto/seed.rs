use playdqmj1_proto::{
    DigestKey, FRAME_HEADER_LEN, Incoming, ProtoError, ServerMessage, decode_server_frame,
    seed_commitment, turn_digest, turn_prng_words, verify_seed,
};

use crate::fixture::{CANCELLED, ENDED, MATCH_ID, SEED, TestResult, server_frame};

const COMMITMENT: [u8; 32] = [
    0x69, 0x77, 0xf0, 0x0e, 0x35, 0x84, 0x39, 0x10, 0x1e, 0xbb, 0xef, 0x31, 0x91, 0x0e, 0xd1, 0x3d,
    0xb6, 0x67, 0xd5, 0x41, 0x1b, 0x72, 0xf5, 0x0f, 0xf6, 0x12, 0x54, 0xbb, 0x69, 0xf6, 0x84, 0xf0,
];

fn key() -> DigestKey {
    DigestKey(seed())
}

fn seed() -> [u8; 32] {
    core::array::from_fn(|index| index.to_le_bytes()[0])
}

#[test]
fn commitment_matches_the_frozen_digest() {
    assert_eq!(seed_commitment(MATCH_ID, &seed()), COMMITMENT);
}

#[test]
fn revealed_seed_is_checked_against_its_commitment_and_match() {
    let seed = seed();
    assert_eq!(verify_seed(MATCH_ID, &seed, &COMMITMENT), Ok(()));
    assert_eq!(
        verify_seed(MATCH_ID + 1, &seed, &COMMITMENT),
        Err(ProtoError::SeedMismatch)
    );
    let mut other = seed;
    other[31] ^= 1;
    assert_eq!(
        verify_seed(MATCH_ID, &other, &COMMITMENT),
        Err(ProtoError::SeedMismatch)
    );
}

#[test]
fn turn_generator_words_match_the_frozen_digests() {
    let frozen = [
        (0, [0x04A2_DE2B, 0x2DC4_D13D]),
        (1, [0x4915_AA82, 0xB7B2_061B]),
        (0x0102, [0x6018_B2EE, 0x0D67_A999]),
    ];
    for (turn, words) in frozen {
        assert_eq!(turn_prng_words(MATCH_ID, &seed(), turn), words);
    }
    assert_ne!(turn_prng_words(MATCH_ID + 1, &seed(), 0), frozen[0].1);
}

#[test]
fn turn_digests_match_the_frozen_bytes() {
    let frozen = [
        (0, 0, [0x5E, 0xD9, 0xCD, 0xA8, 0x72, 0xAC, 0x8D, 0x2C]),
        (
            1,
            0x0123_4567_89AB_CDEF,
            [0x87, 0x51, 0x75, 0xF1, 0x8A, 0x2E, 0xEA, 0xB5],
        ),
        (
            0x0102,
            u64::MAX,
            [0x53, 0x33, 0x63, 0xB3, 0x16, 0x56, 0xB1, 0xCC],
        ),
    ];
    for (turn, state, digest) in frozen {
        assert_eq!(turn_digest(&key(), MATCH_ID, turn, state), digest);
    }
}

#[test]
fn a_turn_digest_depends_on_the_key_the_match_the_turn_and_the_state() {
    let reference = turn_digest(&key(), MATCH_ID, 1, 7);
    let mut other = key();
    other.0[31] ^= 1;
    for digest in [
        turn_digest(&other, MATCH_ID, 1, 7),
        turn_digest(&key(), MATCH_ID + 1, 1, 7),
        turn_digest(&key(), MATCH_ID, 2, 7),
        turn_digest(&key(), MATCH_ID, 1, 8),
    ] {
        assert_ne!(digest, reference);
    }
}

#[test]
fn a_digest_key_is_never_printed() {
    assert_eq!(format!("{:?}", key()), "DigestKey(..)");
}

#[test]
fn a_published_seed_is_checked_against_the_commitment_of_its_match() -> TestResult {
    let commitment = seed_commitment(MATCH_ID, &SEED);
    let frame = server_frame(&ServerMessage::SeedPublished {
        match_id: MATCH_ID,
        seed: SEED,
    })?;
    let Incoming::Message(ServerMessage::SeedPublished { match_id, seed }) =
        decode_server_frame(&frame)?
    else {
        return Err("expected a seed".into());
    };
    assert_eq!(verify_seed(match_id, &seed, &commitment), Ok(()));
    for at in FRAME_HEADER_LEN..frame.len() {
        let mut altered = frame.clone();
        altered[at] ^= 1;
        let Incoming::Message(ServerMessage::SeedPublished { match_id, seed }) =
            decode_server_frame(&altered)?
        else {
            return Err("expected a seed".into());
        };
        let verdict = verify_seed(match_id, &seed, &commitment);
        assert_eq!(verdict, Err(ProtoError::SeedMismatch));
    }
    Ok(())
}

#[test]
fn the_end_of_a_match_never_holds_its_seed() -> TestResult {
    for ended in [ENDED, CANCELLED] {
        let frame = server_frame(&ServerMessage::MatchEnded(ended))?;
        assert!(frame.len() < SEED.len(), "{}", frame.len());
    }
    Ok(())
}
