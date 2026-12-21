use playdqmj1_proto::{
    ALG_MASK_ED25519, AuthAccepted, BattleTeamSnapshot, ClientAction, ClientAuth, ClientMessage,
    KeyId, League, MAX_FRAME_LEN, MAX_TEAM_SIZE, MatchEndReason, MatchEnded, MatchStarted,
    Nickname, PROTO_MAGIC, PROTO_VERSION, ProtoError, ProtocolErrorCode, ProtocolErrorFrame,
    QueueJoin, QueueStatus, RoomCode, RoomCreate, RoomCreated, RoomJoin, RoomRole, ServerHello,
    ServerMessage, Sha256, SignatureAlgorithm, SignatureVerifier, SubmitTurnOrders, TeamMonster,
    TurnResolved, build_auth_transcript, decode_client_frame, decode_server_frame,
    encode_client_frame, encode_server_frame, leading_zero_bits, sha256, solve_pow,
    verify_client_auth, verify_pow,
};
use playdqmj1_sim::{
    ActionKind, ActionOutcome, BattleEvent, BattleMode, BattlePrng, BattleState, Combatant,
    CombatantFlags, EventBuffer, PrngState, StatKind, TurnSummary,
};

fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        use std::fmt::Write;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

struct ExactTranscriptVerifier<'a> {
    key: [u8; 32],
    transcript: &'a [u8],
    sig: [u8; 64],
}

impl SignatureVerifier for ExactTranscriptVerifier<'_> {
    fn verify(
        &self,
        alg: SignatureAlgorithm,
        public_key: &[u8; 32],
        message: &[u8],
        signature: &[u8; 64],
    ) -> bool {
        alg == SignatureAlgorithm::Ed25519
            && *public_key == self.key
            && message == self.transcript
            && *signature == self.sig
    }
}

fn sample_team() -> Result<BattleTeamSnapshot, ProtoError> {
    let slime = TeamMonster {
        species_id: 1,
        level: 25,
        max_hp: 180,
        max_mp: 60,
        attack: 120,
        defense: 95,
        agility: 110,
        wisdom: 85,
        resistances: [1; 20],
        evasion_tier: 1,
        crit_denom: 32,
    };
    BattleTeamSnapshot::new(&[slime])
}

#[test]
fn sha256_matches_nist_fips_180_4_vectors() {
    assert_eq!(
        hex(&sha256(b"")),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        hex(&sha256(b"abc")),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(
        hex(&sha256(
            b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"
        )),
        "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
    );
    let mut streaming = Sha256::new();
    let chunk = [b'a'; 1_000];
    for _ in 0..1_000 {
        streaming.update(&chunk);
    }
    assert_eq!(
        hex(&streaming.finalize()),
        "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"
    );
    assert_eq!(
        hex(&sha256(&[b'x'; 55])),
        "d5e285683cd4efc02d021a5c62014694958901005d6f71e89e0989fac77e4072"
    );
    assert_eq!(
        hex(&sha256(&[b'x'; 56])),
        "04c26261370ee7541549d16dee320c723e3fd14671e66a099afe0a377c16888e"
    );
    assert_eq!(
        hex(&sha256(&[b'x'; 63])),
        "75220b47218278e656f2013bb8f0c455a25eaf01e86c64924e9d48d89776d6f2"
    );
    assert_eq!(
        hex(&sha256(&[b'x'; 64])),
        "7ce100971f64e7001e8fe5a51973ecdfe1ced42befe7ee8d5fd6219506b5393c"
    );
    assert_eq!(
        hex(&sha256(&[b'x'; 65])),
        "9537c5fdf120482f7d58d25e9ed583f52c02b4e304ea814db1633ad565aed7e9"
    );
    assert_eq!(
        leading_zero_bits(&[
            0x00, 0x0F, 0xFF, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            0, 0, 0, 0, 0, 0
        ]),
        12
    );
}

#[test]
fn identity_pow_and_auth_verification_enforce_all_guards() -> Result<(), ProtoError> {
    let challenge = [0xABu8; 32];
    let client_nonce = [0xCDu8; 16];
    let pubkey = [0x33u8; 32];
    let sig = [0x77u8; 64];
    let key_id = KeyId::derive(SignatureAlgorithm::Ed25519, &pubkey);
    let nick = Nickname::from_str_checked("Scout01")?;
    let Some(pow_nonce) = solve_pow(&challenge, &client_nonce, 8, 100_000) else {
        return Err(ProtoError::InsufficientProofOfWork {
            required: 8,
            actual: 0,
        });
    };
    verify_pow(&challenge, &client_nonce, pow_nonce, 8)?;

    let transcript = build_auth_transcript(
        SignatureAlgorithm::Ed25519,
        key_id,
        &challenge,
        &client_nonce,
        1_750_000_000,
        &nick,
    );
    assert!(transcript.as_bytes().starts_with(b"playdqmj1-auth-v1"));

    let auth = ClientAuth {
        alg: SignatureAlgorithm::Ed25519,
        key_id,
        public_key: pubkey,
        client_nonce,
        pow_nonce,
        nickname: nick,
        signature: sig,
    };
    let verifier = ExactTranscriptVerifier {
        key: pubkey,
        transcript: transcript.as_bytes(),
        sig,
    };
    verify_client_auth(&challenge, 1_750_000_000, 8, &auth, &verifier)?;

    assert_eq!(
        verify_client_auth(&challenge, 1_750_000_001, 8, &auth, &verifier),
        Err(ProtoError::SignatureRejected)
    );
    assert_eq!(
        verify_pow(&challenge, &client_nonce, pow_nonce, 33),
        Err(ProtoError::InvalidPowDifficulty(33))
    );

    let mut bad_key = auth;
    bad_key.key_id = KeyId([0u8; 16]);
    assert_eq!(
        verify_client_auth(&challenge, 1_750_000_000, 8, &bad_key, &verifier),
        Err(ProtoError::KeyIdMismatch)
    );

    let mut bad_sig = auth;
    bad_sig.signature[0] ^= 0xFF;
    assert_eq!(
        verify_client_auth(&challenge, 1_750_000_000, 8, &bad_sig, &verifier),
        Err(ProtoError::SignatureRejected)
    );

    let bad_pow = verify_pow(&challenge, &client_nonce, pow_nonce, 30);
    assert!(matches!(
        bad_pow,
        Err(ProtoError::InsufficientProofOfWork { required: 30, .. })
    ));
    Ok(())
}

#[test]
fn round_trips_all_client_messages_without_allocation() -> Result<(), ProtoError> {
    let team = sample_team()?;
    let pubkey = [0x11u8; 32];
    let nick = Nickname::from_str_checked("Joker")?;
    let code = RoomCode::from_u32_entropy(0x1234_5678);
    assert_eq!(RoomCode::parse(*code.as_bytes())?, code);

    let mut orders = [ClientAction::default(); MAX_TEAM_SIZE];
    orders[0] = ClientAction {
        actor: 0,
        target: 4,
        kind: ActionKind::Skill(1),
    };
    orders[1] = ClientAction {
        actor: 1,
        target: 1,
        kind: ActionKind::Defend,
    };

    let cases = [
        ClientMessage::Auth(ClientAuth {
            alg: SignatureAlgorithm::Ed25519,
            key_id: KeyId::derive(SignatureAlgorithm::Ed25519, &pubkey),
            public_key: pubkey,
            client_nonce: [0x22u8; 16],
            pow_nonce: 42,
            nickname: nick,
            signature: [0x44u8; 64],
        }),
        ClientMessage::QueueJoin(QueueJoin {
            league: League::Vanilla,
            team,
        }),
        ClientMessage::QueueLeave,
        ClientMessage::RoomCreate(RoomCreate {
            league: League::Untested,
            allow_spectators: true,
            team,
        }),
        ClientMessage::RoomJoin(RoomJoin {
            code,
            role: RoomRole::Player,
            team: Some(team),
        }),
        ClientMessage::RoomJoin(RoomJoin {
            code,
            role: RoomRole::Spectator,
            team: None,
        }),
        ClientMessage::RoomLeave,
        ClientMessage::SubmitTurnOrders(SubmitTurnOrders {
            match_id: 99,
            turn: 3,
            count: 2,
            actions: orders,
        }),
        ClientMessage::Forfeit { match_id: 99 },
        ClientMessage::Ping { seq: 7 },
    ];

    let mut buf = [0u8; MAX_FRAME_LEN];
    for msg in cases {
        let len = encode_client_frame(&msg, &mut buf)?;
        assert_eq!(&buf[0..4], &PROTO_MAGIC);
        assert_eq!(buf[4], PROTO_VERSION);
        let decoded = decode_client_frame(&buf[..len])?;
        assert_eq!(decoded, msg);
        assert!(decode_server_frame(&buf[..len]).is_err());
    }
    Ok(())
}

#[test]
fn round_trips_all_server_messages_without_allocation() -> Result<(), ProtoError> {
    let nick = Nickname::from_str_checked("Rival")?;
    let code = RoomCode::from_u32_entropy(0xDEAD_BEEF);
    let mut state = BattleState {
        mode: BattleMode::WifiSynced,
        turn: 1,
        player_side_bit: 0,
        enemy_side_bit: 4,
        prng: BattlePrng::new(PrngState::new(1, 2), PrngState::new(3, 4)),
        combatants: [Combatant::default(); 8],
    };
    state.combatants[0] = sample_team()?.members()[0].to_combatant(0);
    state.combatants[4] = sample_team()?.members()[0].to_combatant(1);
    assert!(state.combatants[0].flags.contains(CombatantFlags::ACTIVE));

    let mut events = EventBuffer::new();
    let sample_events = [
        BattleEvent {
            actor: 0,
            target: 4,
            tokugi_id: 0,
            outcome: ActionOutcome::HitDamage { amount: 24 },
            target_hp_after: 156,
        },
        BattleEvent {
            actor: 4,
            target: 4,
            tokugi_id: 41,
            outcome: ActionOutcome::StatChanged {
                stat: StatKind::Attack,
                stage: 2,
            },
            target_hp_after: 156,
        },
    ];
    for ev in sample_events {
        events
            .push(ev)
            .map_err(|_| ProtoError::InvalidEventCount { count: 2, max: 64 })?;
    }

    let cases = [
        ServerMessage::Hello(ServerHello {
            challenge_nonce: [0xAAu8; 32],
            rules_digest: [0xBBu8; 32],
            server_time_s: 1_750_000_000,
            expires_at_s: 1_750_000_030,
            pow_difficulty: 12,
            supported_alg_mask: ALG_MASK_ED25519,
        }),
        ServerMessage::AuthAccepted(AuthAccepted {
            session_id: 1234,
            server_time_s: 1_750_000_001,
        }),
        ServerMessage::Error(ProtocolErrorFrame {
            code: ProtocolErrorCode::InvalidTeam,
            detail_code: 404,
        }),
        ServerMessage::QueueStatus(QueueStatus {
            league: League::Vanilla,
            waiting_count: 14,
        }),
        ServerMessage::RoomCreated(RoomCreated {
            code,
            league: League::Untested,
        }),
        ServerMessage::MatchStarted(MatchStarted {
            match_id: 55,
            league: League::Vanilla,
            your_side: 0,
            opponent_nick: nick,
            initial_state: state,
        }),
        ServerMessage::TurnResolved(TurnResolved {
            match_id: 55,
            summary: TurnSummary {
                turn: 2,
                pre_digest: 0x1111,
                post_digest: 0x2222,
                prng_draws: 5,
                events_written: 2,
            },
            events,
        }),
        ServerMessage::MatchEnded(MatchEnded {
            match_id: 55,
            winner_side: 0,
            reason: MatchEndReason::Knockout,
            rating_delta_p0: 16,
            rating_delta_p1: -16,
        }),
        ServerMessage::Pong { seq: 7 },
    ];

    let mut buf = [0u8; MAX_FRAME_LEN];
    for msg in cases {
        let len = encode_server_frame(&msg, &mut buf)?;
        let decoded = decode_server_frame(&buf[..len])?;
        assert_eq!(decoded, msg);
        assert!(decode_client_frame(&buf[..len]).is_err());
    }
    Ok(())
}

#[test]
fn rejects_malformed_headers_nicknames_rooms_and_bounds() {
    assert!(matches!(
        decode_client_frame(b"BAD"),
        Err(ProtoError::Truncated { .. })
    ));
    assert!(matches!(
        decode_client_frame(b"XXXX\x01\x03\x00\x00"),
        Err(ProtoError::InvalidMagic { .. })
    ));
    assert!(matches!(
        decode_client_frame(b"DQMP\x02\x03\x00\x00"),
        Err(ProtoError::UnsupportedVersion {
            expected: 1,
            actual: 2
        })
    ));
    assert!(matches!(
        decode_client_frame(b"DQMP\x01\x03\x01\x00\x00"),
        Err(ProtoError::TrailingBytes { remaining: 1 })
    ));
    assert!(matches!(
        decode_client_frame(b"DQMP\x01\x03\x00\x09"),
        Err(ProtoError::PayloadTooLarge { .. })
    ));
    assert_eq!(
        Nickname::from_str_checked(""),
        Err(ProtoError::InvalidNickname)
    );
    assert_eq!(
        Nickname::from_str_checked(" padded "),
        Err(ProtoError::InvalidNickname)
    );
    assert_eq!(
        Nickname::from_str_checked("bad\nname"),
        Err(ProtoError::InvalidNickname)
    );
    assert_eq!(
        Nickname::from_str_checked("0123456789abcdefX"),
        Err(ProtoError::InvalidNickname)
    );
    assert_eq!(
        RoomCode::parse(*b"000000"),
        Err(ProtoError::InvalidRoomCode)
    );
    assert_eq!(League::from_raw(0), Err(ProtoError::InvalidLeague(0)));
    assert_eq!(League::from_raw(3), Err(ProtoError::InvalidLeague(3)));

    let mut small = [0u8; 4];
    assert!(matches!(
        encode_client_frame(&ClientMessage::QueueLeave, &mut small),
        Err(ProtoError::BufferTooSmall { .. })
    ));

    let bad_monster = TeamMonster {
        level: 0,
        ..TeamMonster::default()
    };
    assert_eq!(
        BattleTeamSnapshot::new(&[bad_monster]),
        Err(ProtoError::InvalidCombatant { index: 0 })
    );

    let mut bad_order_buf = [0u8; MAX_FRAME_LEN];
    let bad_orders = SubmitTurnOrders {
        match_id: 1,
        turn: 0,
        count: 1,
        actions: [
            ClientAction {
                actor: 8,
                target: 0,
                kind: ActionKind::Attack,
            },
            ClientAction::default(),
            ClientAction::default(),
        ],
    };
    assert_eq!(
        encode_client_frame(
            &ClientMessage::SubmitTurnOrders(bad_orders),
            &mut bad_order_buf
        ),
        Err(ProtoError::InvalidSlot(8))
    );
}

#[test]
fn rejects_non_canonical_client_frames() -> Result<(), ProtoError> {
    let mut buf = [0u8; MAX_FRAME_LEN];
    let team = sample_team()?;
    let code = RoomCode::from_u32_entropy(42);
    assert_eq!(
        encode_client_frame(
            &ClientMessage::RoomJoin(RoomJoin {
                code,
                role: RoomRole::Spectator,
                team: Some(team),
            }),
            &mut buf
        ),
        Err(ProtoError::InvalidTeamSize { count: 1, max: 0 })
    );
    assert_eq!(
        encode_client_frame(
            &ClientMessage::RoomJoin(RoomJoin {
                code,
                role: RoomRole::Player,
                team: None,
            }),
            &mut buf
        ),
        Err(ProtoError::InvalidTeamSize {
            count: 0,
            max: MAX_TEAM_SIZE
        })
    );
    let bad_orders = [
        b'D', b'Q', b'M', b'P', 1, 0x07, 15, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 4, 0, 99,
    ];
    assert_eq!(
        decode_client_frame(&bad_orders),
        Err(ProtoError::InvalidActionKind(0))
    );
    assert!(matches!(
        decode_client_frame(b"DQMP\x01\x03\x05\x00"),
        Err(ProtoError::LengthMismatch {
            declared: 5,
            actual: 0
        })
    ));
    let bad_bool = [b'D', b'Q', b'M', b'P', 1, 0x04, 2, 0, 1, 2];
    assert_eq!(
        decode_client_frame(&bad_bool),
        Err(ProtoError::InvalidBool(2))
    );
    Ok(())
}

#[test]
fn rejects_asymmetric_server_frames() {
    let mut buf = [0u8; MAX_FRAME_LEN];
    let bad_hello = ServerMessage::Hello(ServerHello {
        challenge_nonce: [0; 32],
        rules_digest: [0; 32],
        server_time_s: 0,
        expires_at_s: 0,
        pow_difficulty: 33,
        supported_alg_mask: ALG_MASK_ED25519,
    });
    assert_eq!(
        encode_server_frame(&bad_hello, &mut buf),
        Err(ProtoError::InvalidPowDifficulty(33))
    );
    let bad_mask = ServerMessage::Hello(ServerHello {
        challenge_nonce: [0; 32],
        rules_digest: [0; 32],
        server_time_s: 0,
        expires_at_s: 0,
        pow_difficulty: 8,
        supported_alg_mask: 0,
    });
    assert_eq!(
        encode_server_frame(&bad_mask, &mut buf),
        Err(ProtoError::InvalidAlgMask(0))
    );
    let bad_turn = ServerMessage::TurnResolved(TurnResolved {
        match_id: 1,
        summary: TurnSummary {
            turn: 1,
            pre_digest: 0,
            post_digest: 0,
            prng_draws: 0,
            events_written: 1,
        },
        events: EventBuffer::new(),
    });
    assert!(matches!(
        encode_server_frame(&bad_turn, &mut buf),
        Err(ProtoError::InvalidEventCount { .. })
    ));
    let mut bad_ev = EventBuffer::new();
    let _ = bad_ev.push(BattleEvent {
        actor: 9,
        target: 0,
        tokugi_id: 0,
        outcome: ActionOutcome::Guarded,
        target_hp_after: 10,
    });
    let bad_slot_turn = ServerMessage::TurnResolved(TurnResolved {
        match_id: 1,
        summary: TurnSummary {
            turn: 1,
            pre_digest: 0,
            post_digest: 0,
            prng_draws: 0,
            events_written: 1,
        },
        events: bad_ev,
    });
    assert_eq!(
        encode_server_frame(&bad_slot_turn, &mut buf),
        Err(ProtoError::InvalidSlot(9))
    );
    let bad_end = ServerMessage::MatchEnded(MatchEnded {
        match_id: 1,
        winner_side: 3,
        reason: MatchEndReason::Knockout,
        rating_delta_p0: 0,
        rating_delta_p1: 0,
    });
    assert_eq!(
        encode_server_frame(&bad_end, &mut buf),
        Err(ProtoError::InvalidSide(3))
    );
}
