use playdqmj1_proto::{
    AUTH_TRANSCRIPT_MAX_LEN, AuthChallenge, AuthClaims, ClientAuth, KeyId, MAX_POW_DIFFICULTY,
    MAX_SERVER_NAME_LEN, Nickname, ProtoError, RoomCode, ServerName, SignatureAlgorithm,
    SignatureVerifier, Version, build_auth_transcript, leading_zero_bits, pow_digest, solve_pow,
    verify_client_auth, verify_pow,
};

use crate::fixture::{
    CHALLENGE, EXPIRES_AT_MS, NOW_MS, SERVER_NAME, SIGNATURE, TestResult, claims, unhex,
};

const DIFFICULTY: u8 = 8;
const TRANSCRIPT: &str = "706c617964716d6a312d617574682d76321400706c61792e64716d6a312e77696b693a38343433ab\
     abababababababababababababababababababababababababababababababab5121749701000001\
     ec3d70cd4ca359b5e23c20d1e939f2d3d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325\
     af021a68f707511acdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcd65000000000000000753636f75743031\
     01000200040301000080";

const fn challenge(expires_at_ms: u64) -> AuthChallenge {
    AuthChallenge {
        nonce: CHALLENGE,
        expires_at_ms,
        pow_difficulty: DIFFICULTY,
    }
}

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
    let name = ServerName::parse(SERVER_NAME)?;
    let check = |expires_at_ms, auth: &ClientAuth| {
        verify_client_auth(&name, &challenge(expires_at_ms), NOW_MS, auth, &verifier)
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
fn a_challenge_relayed_by_another_server_is_refused() -> TestResult {
    let verifier = FrozenTranscript(unhex(TRANSCRIPT)?);
    let auth = ClientAuth {
        claims: claims()?,
        signature: SIGNATURE,
    };
    let check = |name: &str| -> TestResult<Result<(), ProtoError>> {
        let name = ServerName::parse(name)?;
        Ok(verify_client_auth(
            &name,
            &challenge(EXPIRES_AT_MS),
            NOW_MS,
            &auth,
            &verifier,
        ))
    };
    assert_eq!(check(SERVER_NAME)?, Ok(()));
    for name in [
        "play.dqmj1.wiki",
        "play.dqmj1.wiki:8444",
        "relay.example:8443",
    ] {
        assert_eq!(check(name)?, Err(ProtoError::SignatureRejected), "{name}");
    }
    Ok(())
}

#[test]
fn an_expired_challenge_is_refused_before_any_other_check() -> TestResult {
    let verifier = FrozenTranscript(unhex(TRANSCRIPT)?);
    let name = ServerName::parse(SERVER_NAME)?;
    let auth = ClientAuth {
        claims: claims()?,
        signature: SIGNATURE,
    };
    let mut worthless = auth;
    worthless.claims.key_id = KeyId([0; 16]);
    worthless.claims.pow_nonce = 0;
    worthless.signature = [0; 64];
    let check = |now_ms, auth: &ClientAuth| {
        verify_client_auth(&name, &challenge(EXPIRES_AT_MS), now_ms, auth, &verifier)
    };
    for now_ms in [0, EXPIRES_AT_MS - 1] {
        assert_eq!(check(now_ms, &auth), Ok(()));
    }
    for now_ms in [EXPIRES_AT_MS, EXPIRES_AT_MS + 1, u64::MAX] {
        let expired = Err(ProtoError::ChallengeExpired {
            expires_at_ms: EXPIRES_AT_MS,
            now_ms,
        });
        assert_eq!(check(now_ms, &auth), expired);
        assert_eq!(check(now_ms, &worthless), expired);
    }
    Ok(())
}

fn longest_server_name() -> String {
    let label = "z".repeat(63);
    let host = [&label[..], &label, &label, &label[..61]].join(".");
    format!("{host}:65535")
}

#[test]
fn server_names_are_a_lowercase_host_and_an_optional_port() -> TestResult {
    let longest = longest_server_name();
    assert_eq!(longest.len(), MAX_SERVER_NAME_LEN);
    for name in [
        "play.dqmj1.wiki",
        "localhost:1",
        "127.0.0.1:8080",
        "a:79",
        "a:81",
        "a:442",
        "a:444",
        "a:4430",
        "xn--caf-dma.example",
        "a",
        &longest,
    ] {
        assert_eq!(ServerName::parse(name)?.as_str(), name);
    }
    let refused = [
        "",
        ".",
        "a..b",
        ".a",
        "a.",
        "-a",
        "a-",
        "a.-b",
        "Play.dqmj1.wiki",
        "café.example",
        "a_b",
        "a b",
        "a/b",
        "wss://a",
        "user@a",
        "a\0",
        ":80",
        "a:",
        "a:0",
        "a:080",
        "a:+80",
        "a: 80",
        "a:65536",
        "a:80",
        "a:443",
        "play.dqmj1.wiki:443",
        "127.0.0.1:80",
        "a:80:80",
        "[::1]:80",
        &"a".repeat(64),
        &format!("a{longest}"),
        &format!("{longest}0"),
    ];
    for name in refused {
        let verdict = ServerName::parse(name);
        assert_eq!(verdict, Err(ProtoError::InvalidServerName), "{name:?}");
    }
    let label = "z".repeat(63);
    let too_long = [&label[..], &label, &label, &label[..62]].join(".");
    assert_eq!(too_long.len(), 254);
    let refused = Err(ProtoError::InvalidServerName);
    assert_eq!(ServerName::parse(&too_long), refused);
    Ok(())
}

#[test]
fn transcript_covers_every_field_and_the_challenge() -> TestResult {
    let base = claims()?;
    let name = ServerName::parse(SERVER_NAME)?;
    let transcript =
        |claims: &AuthClaims| build_auth_transcript(&name, &CHALLENGE, EXPIRES_AT_MS, claims);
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
    let other_challenge = build_auth_transcript(&name, &[0; 32], EXPIRES_AT_MS, &base)?;
    assert_ne!(other_challenge, reference);
    let elsewhere = ServerName::parse("play.dqmj1.wiki")?;
    let other_server = build_auth_transcript(&elsewhere, &CHALLENGE, EXPIRES_AT_MS, &base)?;
    assert_ne!(other_server, reference);
    Ok(())
}

#[test]
fn longest_names_fill_the_transcript_buffer() -> TestResult {
    let claims = AuthClaims {
        nickname: Nickname::from_str_checked("0123456789abcdef")?,
        ..claims()?
    };
    let name = ServerName::parse(&longest_server_name())?;
    let transcript = build_auth_transcript(&name, &CHALLENGE, u64::MAX, &claims)?;
    assert_eq!(AUTH_TRANSCRIPT_MAX_LEN, 418);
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
fn a_proof_of_work_needs_every_bit_of_its_difficulty() -> TestResult {
    let nonce = claims()?.client_nonce;
    let mut counted = [0; 2];
    for pow_nonce in 0..3_000 {
        let bits = leading_zero_bits(&pow_digest(&CHALLENGE, &nonce, pow_nonce));
        let expected = if bits >= DIFFICULTY {
            Ok(())
        } else {
            Err(ProtoError::InsufficientProofOfWork {
                required: DIFFICULTY,
                actual: bits,
            })
        };
        let verdict = verify_pow(&CHALLENGE, &nonce, pow_nonce, DIFFICULTY);
        assert_eq!(verdict, expected, "{pow_nonce}");
        counted[0] += usize::from(bits == DIFFICULTY - 1);
        counted[1] += usize::from(bits == DIFFICULTY);
    }
    assert!(counted.iter().all(|&count| count > 0), "{counted:?}");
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
        '\u{2800}',
        '\u{3164}',
        '\u{FE0F}',
        '\u{FEFF}',
        '\u{FFA0}',
        '\u{FFF9}',
        '\u{1BCA0}',
        '\u{1D159}',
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
fn hidden_characters_are_refused_over_their_whole_range() {
    let hidden = [
        0x00AD..=0x00AD,
        0x034F..=0x034F,
        0x061C..=0x061C,
        0x115F..=0x1160,
        0x17B4..=0x17B5,
        0x180B..=0x180F,
        0x200B..=0x200F,
        0x2028..=0x202E,
        0x2060..=0x206F,
        0x2800..=0x2800,
        0x3164..=0x3164,
        0xE000..=0xF8FF,
        0xFE00..=0xFE0F,
        0xFEFF..=0xFEFF,
        0xFFA0..=0xFFA0,
        0xFFF0..=0xFFFB,
        0x1_3441..=0x1_3442,
        0x1_BCA0..=0x1_BCA3,
        0x1_D159..=0x1_D159,
        0x1_D173..=0x1_D17A,
        0xE_0000..=0xE_0FFF,
        0xF_0000..=0x10_FFFF,
    ];
    for character in '\0'..=char::MAX {
        let code = u32::from(character);
        let refused = character.is_control() || hidden.iter().any(|range| range.contains(&code));
        let verdict = Nickname::from_str_checked(&format!("J{character}1"));
        assert_eq!(verdict.is_err(), refused, "{code:#x}");
    }
}

#[test]
fn a_nickname_shows_a_character_before_any_mark() -> TestResult {
    let marks = [
        0x0300..=0x036F,
        0x0483..=0x0489,
        0x0591..=0x05BD,
        0x064B..=0x065F,
        0x1AB0..=0x1ACE,
        0x1DC0..=0x1DFF,
        0x20D0..=0x20F0,
        0x302A..=0x302D,
        0x3099..=0x309A,
        0xFE20..=0xFE2F,
        0x0903..=0x0903,
        0x1_E8D0..=0x1_E8D6,
    ];
    for mark in marks.into_iter().flatten().filter_map(char::from_u32) {
        for name in [
            format!("{mark}"),
            format!("{mark}{mark}"),
            format!("{mark}Joker"),
        ] {
            let refused = Nickname::from_str_checked(&name);
            assert_eq!(refused, Err(ProtoError::InvalidNickname), "{name:?}");
        }
    }
    for name in [
        "Zoe\u{0301}",
        "か\u{3099}",
        "ｶﾞ",
        "a\u{0301}\u{0302}",
        "ﾞ",
        "\u{0378}",
    ] {
        assert_eq!(Nickname::from_str_checked(name)?.as_str(), name);
    }
    Ok(())
}

#[test]
fn only_marks_and_blanks_are_refused_at_the_start_alone() {
    let accepted = |name: String| Nickname::from_str_checked(&name).is_ok();
    let kept_from_the_start = ('\0'..=char::MAX)
        .filter(|character| accepted(format!("J{character}1")))
        .filter(|character| !accepted(format!("{character}1")));
    assert_eq!(kept_from_the_start.count(), 2_501 + 198 - 263 + 17);
}

#[test]
fn a_nickname_starts_with_any_letter_of_the_game_languages() -> TestResult {
    let letters = [
        0x0021..=0x007E,
        0x00A1..=0x00AC,
        0x00AE..=0x017F,
        0x3041..=0x3096,
        0x309B..=0x30FF,
        0x4E00..=0x9FFF,
        0xFF01..=0xFF9D,
    ];
    for letter in letters.into_iter().flatten().filter_map(char::from_u32) {
        for name in [format!("{letter}"), format!("{letter}{letter}")] {
            assert_eq!(Nickname::from_str_checked(&name)?.as_str(), name);
        }
    }
    for name in [
        "Señor Œuf",
        "¿Él?",
        "Größe",
        "Perché",
        "L'été",
        "スライム",
        "竜王",
        "ロト　竜",
        "ドラゴンの",
    ] {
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
