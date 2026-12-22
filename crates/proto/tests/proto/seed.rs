use playdqmj1_proto::{ProtoError, seed_commitment, turn_prng_words, verify_seed};

use crate::fixture::MATCH_ID;

const COMMITMENT: [u8; 32] = [
    0x69, 0x77, 0xf0, 0x0e, 0x35, 0x84, 0x39, 0x10, 0x1e, 0xbb, 0xef, 0x31, 0x91, 0x0e, 0xd1, 0x3d,
    0xb6, 0x67, 0xd5, 0x41, 0x1b, 0x72, 0xf5, 0x0f, 0xf6, 0x12, 0x54, 0xbb, 0x69, 0xf6, 0x84, 0xf0,
];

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
