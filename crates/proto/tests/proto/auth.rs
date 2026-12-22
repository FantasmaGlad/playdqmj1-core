use playdqmj1_proto::{
    AUTH_TRANSCRIPT_MAX_LEN, AuthClaims, ClientAuth, KeyId, MAX_POW_DIFFICULTY, Nickname,
    ProtoError, RoomCode, SignatureAlgorithm, SignatureVerifier, Version, build_auth_transcript,
    leading_zero_bits, solve_pow, verify_client_auth, verify_pow,
};

use crate::fixture::{CHALLENGE, EXPIRES_AT_MS, SIGNATURE, TestResult, claims, unhex};

const DIFFICULTY: u8 = 8;
const TRANSCRIPT: &str = "706c617964716d6a312d617574682d7632ababababababababababababababababababababab\
     abababababababababababab5121749701000001ec3d70cd4ca359b5e23c20d1e939f2d3d75a\
     980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511acdcdcdcdcdcdcdcd\
     cdcdcdcdcdcdcdcd65000000000000000753636f7574303101000200040301000080";

struct FrozenTranscript(Vec<u8>);

impl SignatureVerifier for FrozenTranscript {
    fn verify(
        &self,
        _alg: SignatureAlgorithm,
        _public_key: &[u8; 32],
        message: &[u8],
        signature: &[u8; 64],
    ) -> bool {
        message == self.0 && *signature == SIGNATURE
    }
}

#[test]
fn authentication_accepts_the_frozen_transcript_only() -> TestResult {
    let verifier = FrozenTranscript(unhex(TRANSCRIPT)?);
    let check = |expires_at_ms, auth: &ClientAuth| {
        let challenge = &CHALLENGE;
        verify_client_auth(challenge, expires_at_ms, DIFFICULTY, auth, &verifier)
    };
    let auth = ClientAuth {
        claims: claims()?,
        signature: SIGNATURE,
    };
    assert_eq!(check(EXPIRES_AT_MS, &auth), Ok(()));
    assert_eq!(
        check(EXPIRES_AT_MS + 1, &auth),
        Err(ProtoError::SignatureRejected)
    );
    let mut forged = auth;
    forged.signature[0] ^= 1;
    assert_eq!(
        check(EXPIRES_AT_MS, &forged),
        Err(ProtoError::SignatureRejected)
    );
    let mut stolen = auth;
    stolen.claims.key_id = KeyId([0; 16]);
    assert_eq!(
        check(EXPIRES_AT_MS, &stolen),
        Err(ProtoError::KeyIdMismatch)
    );
    let mut lazy = auth;
    lazy.claims.pow_nonce = 0;
    assert!(matches!(
        check(EXPIRES_AT_MS, &lazy),
        Err(ProtoError::InsufficientProofOfWork { required: 8, .. })
    ));
    Ok(())
}

#[test]
fn transcript_covers_every_field_and_the_challenge() -> TestResult {
    let base = claims()?;
    let transcript = |claims: &AuthClaims| build_auth_transcript(&CHALLENGE, EXPIRES_AT_MS, claims);
    let reference = transcript(&base)?;
    let version = base.client_version;
    let altered = [
        AuthClaims {
            key_id: KeyId([0; 16]),
            ..base
        },
        AuthClaims {
            public_key: [0; 32],
            ..base
        },
        AuthClaims {
            client_nonce: [0; 16],
            ..base
        },
        AuthClaims {
            pow_nonce: base.pow_nonce + 1,
            ..base
        },
        AuthClaims {
            nickname: Nickname::from_str_checked("Scout02")?,
            ..base
        },
        AuthClaims {
            client_version: Version {
                patch: version.patch + 1,
                ..version
            },
            ..base
        },
        AuthClaims {
            capabilities: base.capabilities ^ 2,
            ..base
        },
    ];
    for claims in &altered {
        assert_ne!(transcript(claims)?, reference, "{claims:?}");
    }
    let other_challenge = build_auth_transcript(&[0; 32], EXPIRES_AT_MS, &base)?;
    assert_ne!(other_challenge, reference);
    Ok(())
}

#[test]
fn longest_nickname_fills_the_transcript_buffer() -> TestResult {
    let claims = AuthClaims {
        nickname: Nickname::from_str_checked("0123456789abcdef")?,
        ..claims()?
    };
    let transcript = build_auth_transcript(&CHALLENGE, u64::MAX, &claims)?;
    assert_eq!(transcript.as_bytes().len(), AUTH_TRANSCRIPT_MAX_LEN);
    Ok(())
}

#[test]
fn proof_of_work_is_solved_and_bounded() -> TestResult {
    let claims = claims()?;
    let challenge = &CHALLENGE;
    let nonce = &claims.client_nonce;
    assert_eq!(
        solve_pow(challenge, nonce, DIFFICULTY, 1_000),
        Some(claims.pow_nonce)
    );
    assert_eq!(
        solve_pow(challenge, nonce, DIFFICULTY, claims.pow_nonce),
        None
    );
    assert_eq!(
        solve_pow(challenge, nonce, MAX_POW_DIFFICULTY + 1, 1_000),
        None
    );
    assert_eq!(
        verify_pow(challenge, nonce, claims.pow_nonce, MAX_POW_DIFFICULTY + 1),
        Err(ProtoError::InvalidPowDifficulty(33))
    );
    assert!(matches!(
        verify_pow(challenge, nonce, claims.pow_nonce, 30),
        Err(ProtoError::InsufficientProofOfWork { required: 30, .. })
    ));
    Ok(())
}

#[test]
fn leading_zero_bits_counts_the_zero_prefix_and_saturates() {
    let mut digest = [0u8; 32];
    digest[1] = 0x0F;
    digest[2] = 0xFF;
    assert_eq!(leading_zero_bits(&digest), 12);
    assert_eq!(leading_zero_bits(&[0u8; 32]), u8::MAX);
    assert_eq!(leading_zero_bits(&[0x80; 32]), 0);
}

#[test]
fn nicknames_refuse_characters_that_are_not_displayed() -> TestResult {
    let hidden = [
        '\u{00AD}',
        '\u{034F}',
        '\u{061C}',
        '\u{115F}',
        '\u{17B5}',
        '\u{180E}',
        '\u{200B}',
        '\u{200D}',
        '\u{200F}',
        '\u{2028}',
        '\u{2029}',
        '\u{202A}',
        '\u{202E}',
        '\u{2060}',
        '\u{2066}',
        '\u{2069}',
        '\u{206F}',
        '\u{3164}',
        '\u{FE0F}',
        '\u{FEFF}',
        '\u{FFA0}',
        '\u{FFF9}',
        '\u{1BCA0}',
        '\u{1D173}',
        '\u{E0041}',
    ];
    for character in hidden {
        assert_eq!(
            Nickname::from_str_checked(&format!("Joker{character}1")),
            Err(ProtoError::InvalidNickname),
            "{character:?}"
        );
    }
    for name in ["Zoé", "ドラゴン", "Slime 7", "Ёжик", "سلايم"] {
        assert_eq!(Nickname::from_str_checked(name)?.as_str(), name);
    }
    Ok(())
}

#[test]
fn nicknames_and_room_codes_are_validated() -> TestResult {
    for name in ["", " padded ", "bad\nname", "0123456789abcdefX"] {
        assert_eq!(
            Nickname::from_str_checked(name),
            Err(ProtoError::InvalidNickname)
        );
    }
    assert_eq!(Nickname::parse(&[0xFF]), Err(ProtoError::InvalidNickname));
    assert_eq!(Nickname::from_str_checked("Zoé")?.as_str(), "Zoé");
    assert_eq!(
        RoomCode::parse(*b"000000"),
        Err(ProtoError::InvalidRoomCode)
    );
    let code = RoomCode::from_u32_entropy(0x1234_5678);
    assert_eq!(RoomCode::parse(*code.as_bytes()), Ok(code));
    assert_eq!(code.as_str().len(), 6);
    Ok(())
}
