use core::num::NonZeroU64;

use playdqmj1_proto::{
    ALG_MASK_ED25519, ActionFault, AuthAccepted, AuthClaims, Board, ClientAuth, ClientMessage,
    ErrorDetail, Events, FighterStats, KeyId, League, MAX_CLIENT_FRAME, MAX_SERVER_FRAME,
    MatchEndReason, MatchEnded, MatchStarted, MonsterOrigin, Nickname, Notice, NoticeKind,
    OpponentState, OpponentStatus, OrderList, PlayerCard, ProtoError, ProtocolErrorCode,
    ProtocolErrorFrame, QueueJoin, QueueStatus, RatingChange, RoomCode, RoomCreate, RoomCreated,
    RoomJoin, RoomStatus, SPECTATOR_SIDE, ServerHello, ServerMessage, SignatureAlgorithm,
    SkillGroup, SubmitOrders, Team, TeamMember, TurnResolved, Version, encode_client_frame,
    encode_server_frame,
};
use playdqmj1_sim::{
    ActionKind, BattleOrder, BattleWinner, ChangeSource, Effect, EffectSet, FoeView, Inventory,
    ItemStack, LogEvent, LossCause, LostCause, MissCause, MonsterView, SideEffect, SideView,
    StageSet, StatKind, Traits,
};

pub type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

pub const MATCH_ID: u64 = 0x1122_3344_5566_7788;
pub const NOW_MS: u64 = 1_750_000_000_123;
pub const EXPIRES_AT_MS: u64 = NOW_MS + 30_000;
pub const CHALLENGE: [u8; 32] = [0xAB; 32];
pub const SERVER_NAME: &str = "play.dqmj1.wiki:8443";

pub fn client_frame(message: &ClientMessage) -> Result<Vec<u8>, ProtoError> {
    let mut out = vec![0u8; MAX_CLIENT_FRAME];
    let len = encode_client_frame(message, &mut out)?;
    out.truncate(len);
    Ok(out)
}

pub fn server_frame(message: &ServerMessage<'_>) -> Result<Vec<u8>, ProtoError> {
    let mut out = vec![0u8; MAX_SERVER_FRAME];
    let len = encode_server_frame(message, &mut out)?;
    out.truncate(len);
    Ok(out)
}

pub fn unhex(text: &str) -> TestResult<Vec<u8>> {
    let bytes = (0..text.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(&text[at..at + 2], 16))
        .collect::<Result<_, _>>()?;
    Ok(bytes)
}

pub fn member() -> TestResult<TeamMember> {
    let origin = MonsterOrigin {
        species_id: 0x0102,
        level: 42,
        synthesis: 7,
        skill_groups: [
            SkillGroup {
                group: 11,
                points: 100,
            },
            SkillGroup {
                group: 12,
                points: 0,
            },
            SkillGroup::default(),
        ],
    };
    let traits = Traits::from_bits(Traits::DOUBLE_ACTION | Traits::MP_SAVER);
    Ok(TeamMember {
        origin,
        weapon: 9,
        traits: traits.ok_or("unknown trait")?,
        stats: FighterStats {
            max_hp: 500,
            max_mp: 120,
            attack: 310,
            defense: 205,
            agility: 150,
            wisdom: 99,
        },
    })
}

pub fn items() -> TestResult<Inventory> {
    Ok(Inventory::new(&[
        ItemStack {
            item_id: 5,
            count: 2,
        },
        ItemStack {
            item_id: 200,
            count: 99,
        },
    ])?)
}

pub fn team() -> TestResult<Team> {
    Ok(Team::new(&[member()?], items()?)?)
}

pub const ORDERS: [BattleOrder; 4] = [
    BattleOrder {
        actor: 0,
        target: 4,
        kind: ActionKind::Skill(77),
    },
    BattleOrder {
        actor: 1,
        target: 1,
        kind: ActionKind::PsycheUp,
    },
    BattleOrder {
        actor: 2,
        target: 2,
        kind: ActionKind::Defend,
    },
    BattleOrder {
        actor: 3,
        target: 2,
        kind: ActionKind::Item(5),
    },
];

pub fn room_code() -> Result<RoomCode, ProtoError> {
    RoomCode::parse(*b"JKR234")
}

pub const SIGNATURE: [u8; 64] = [
    0x48, 0xaf, 0x7a, 0xa7, 0x34, 0x3d, 0x94, 0x79, 0x41, 0x16, 0x03, 0x76, 0xc9, 0x86, 0xb8, 0x4b,
    0xd8, 0x8a, 0x92, 0x04, 0x34, 0x89, 0xbd, 0xff, 0xe8, 0xa0, 0x22, 0x10, 0xa1, 0x27, 0xf9, 0xe0,
    0x8b, 0x42, 0x51, 0x38, 0x8a, 0x69, 0xbf, 0x65, 0xdb, 0xc1, 0x46, 0x9a, 0x7b, 0x82, 0x0c, 0xea,
    0xd8, 0x51, 0xe4, 0x27, 0x58, 0x73, 0x86, 0x66, 0xf5, 0x40, 0x99, 0xd0, 0x05, 0x32, 0xce, 0x03,
];

pub fn claims() -> Result<AuthClaims, ProtoError> {
    let public_key = [
        0xd7, 0x5a, 0x98, 0x01, 0x82, 0xb1, 0x0a, 0xb7, 0xd5, 0x4b, 0xfe, 0xd3, 0xc9, 0x64, 0x07,
        0x3a, 0x0e, 0xe1, 0x72, 0xf3, 0xda, 0xa6, 0x23, 0x25, 0xaf, 0x02, 0x1a, 0x68, 0xf7, 0x07,
        0x51, 0x1a,
    ];
    Ok(AuthClaims {
        alg: SignatureAlgorithm::Ed25519,
        key_id: KeyId::derive(SignatureAlgorithm::Ed25519, &public_key),
        public_key,
        client_nonce: [0xCD; 16],
        pow_nonce: 101,
        nickname: Nickname::from_str_checked("Scout01")?,
        client_version: Version {
            major: 1,
            minor: 2,
            patch: 0x0304,
        },
        capabilities: 0x8000_0001,
    })
}

pub fn client_messages() -> TestResult<Vec<ClientMessage>> {
    let league = League::Vanilla;
    let code = room_code()?;
    Ok(vec![
        ClientMessage::Auth(ClientAuth {
            claims: claims()?,
            signature: SIGNATURE,
        }),
        ClientMessage::QueueJoin(QueueJoin {
            league,
            team: team()?,
        }),
        ClientMessage::QueueLeave,
        ClientMessage::RoomCreate(RoomCreate {
            league: League::Untested,
            allow_spectators: true,
            team: team()?,
        }),
        ClientMessage::RoomJoin(RoomJoin {
            code,
            team: Some(team()?),
        }),
        ClientMessage::RoomJoin(RoomJoin { code, team: None }),
        ClientMessage::RoomLeave,
        ClientMessage::SubmitOrders(SubmitOrders {
            match_id: MATCH_ID,
            turn: 0x0203,
            orders: OrderList::new(&ORDERS)?,
        }),
        ClientMessage::Forfeit { match_id: MATCH_ID },
        ClientMessage::Ping { seq: 0x0A0B_0C0D },
        ClientMessage::Resume { match_id: MATCH_ID },
        ClientMessage::Rematch { match_id: MATCH_ID },
    ])
}

pub fn ally(slot: u8) -> MonsterView {
    let mut stages = StageSet::default();
    stages.set(StatKind::Defense, 2, 3);
    stages.set(StatKind::Wisdom, -1, 15);
    let mut effects = EffectSet::EMPTY;
    effects.set(Effect::Poison, 2, 5);
    effects.set(Effect::Memorizing, 1, 0);
    MonsterView {
        slot,
        species_id: 0x0102,
        level: 42,
        hp: 321,
        max_hp: 500,
        mp: 20,
        max_mp: 120,
        attack: 310,
        defense: 410,
        agility: 150,
        wisdom: 99,
        learned_skill: Some(77),
        tension: 2,
        stages,
        effects,
    }
}

pub fn fallen_ally(slot: u8) -> MonsterView {
    MonsterView {
        slot,
        species_id: 9,
        level: 1,
        max_hp: 1,
        ..MonsterView::default()
    }
}

pub fn foe(slot: u8) -> FoeView {
    let mut effects = EffectSet::EMPTY;
    effects.set(Effect::Exposed, 1, 0);
    FoeView {
        slot,
        species_id: 0x0103,
        alive: true,
        tension: 4,
        effects,
        ..FoeView::default()
    }
}

pub fn fallen_foe(slot: u8) -> FoeView {
    FoeView {
        slot,
        species_id: 0x0104,
        ..FoeView::default()
    }
}

pub const SIDES: [SideView; 2] = [
    SideView {
        headwind: true,
        sealed: false,
        interceptor: None,
    },
    SideView {
        headwind: false,
        sealed: true,
        interceptor: Some(5),
    },
];

pub fn player_board() -> Result<Board, ProtoError> {
    Board::new(&[ally(0), fallen_ally(2)], &[foe(4), fallen_foe(5)], SIDES)
}

pub fn spectator_board() -> Result<Board, ProtoError> {
    Board::new(&[], &[foe(0), fallen_foe(4)], SIDES)
}

pub fn started(your_side: u8, board: &Board) -> Result<MatchStarted, ProtoError> {
    Ok(MatchStarted {
        match_id: MATCH_ID,
        league: League::Vanilla,
        ranked: true,
        your_side,
        resumed: false,
        turn: 1,
        deadline_ms: NOW_MS,
        seed_commitment: [0xEE; 32],
        players: [
            PlayerCard {
                nickname: Nickname::from_str_checked("Joker")?,
                key_id: KeyId([0x11; 16]),
                rating: 1_516,
                ranked: true,
            },
            PlayerCard {
                nickname: Nickname::from_str_checked("Zoé")?,
                key_id: KeyId([0x22; 16]),
                rating: -2,
                ranked: false,
            },
        ],
        board: *board,
    })
}

pub const LOG: [LogEvent; 25] = [
    LogEvent::ActionStarted {
        actor: 0,
        target: 4,
        kind: ActionKind::Attack,
    },
    LogEvent::ActionStarted {
        actor: 6,
        target: 2,
        kind: ActionKind::Item(5),
    },
    LogEvent::ActionLost {
        actor: 1,
        cause: LostCause::SideSeal,
    },
    LogEvent::Damaged {
        target: 4,
        amount: 0x0304,
        source: ChangeSource::Trait,
        critical: true,
    },
    LogEvent::Damaged {
        target: 4,
        amount: 1,
        source: ChangeSource::Action,
        critical: false,
    },
    LogEvent::Missed {
        target: 5,
        cause: MissCause::Shrouded,
    },
    LogEvent::Healed {
        target: 0,
        amount: 90,
        source: ChangeSource::Absorption,
    },
    LogEvent::MpChanged {
        target: 2,
        delta: -3,
        source: ChangeSource::Action,
    },
    LogEvent::MpChanged {
        target: 1,
        delta: -4,
        source: ChangeSource::Cost,
    },
    LogEvent::MpChanged {
        target: 5,
        delta: -9,
        source: ChangeSource::Cost,
    },
    LogEvent::Healed {
        target: 5,
        amount: 87,
        source: ChangeSource::Trait,
    },
    LogEvent::MpChanged {
        target: 6,
        delta: 119,
        source: ChangeSource::Action,
    },
    LogEvent::Reflected { from: 4, onto: 0 },
    LogEvent::EffectGained {
        target: 5,
        effect: Effect::PreparedHealing,
        level: 3,
    },
    LogEvent::EffectLost {
        target: 5,
        effect: Effect::Memorizing,
        cause: LossCause::TurnEnd,
    },
    LogEvent::StageChanged {
        target: 1,
        stat: StatKind::Wisdom,
        level: -2,
    },
    LogEvent::TensionChanged {
        target: 1,
        stage: 4,
    },
    LogEvent::SideEffectChanged {
        side: 1,
        effect: SideEffect::Seal,
        active: true,
    },
    LogEvent::ItemUsed {
        actor: 7,
        item_id: 5,
        consumed: true,
    },
    LogEvent::ScoutAttempted {
        target: 4,
        chance_bp: 10_000,
        succeeded: true,
    },
    LogEvent::Fainted { target: 4 },
    LogEvent::Revived { target: 4 },
    LogEvent::Left { target: 6 },
    LogEvent::TurnEnded { turn: 0x0102 },
    LogEvent::BattleEnded {
        winner: BattleWinner::Draw,
    },
];

pub fn resolved<'a>(board: &Board, log: &'a [LogEvent]) -> Result<TurnResolved<'a>, ProtoError> {
    Ok(TurnResolved {
        match_id: MATCH_ID,
        turn: 0x0102,
        turn_digest: [0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88],
        next_deadline_ms: NonZeroU64::new(NOW_MS),
        board: *board,
        events: Events::new(log, board.viewer())?,
    })
}

pub const SEED: [u8; 32] = [0x5A; 32];

pub const ENDED: MatchEnded = MatchEnded {
    match_id: MATCH_ID,
    winner: Some(BattleWinner::Side(1)),
    reason: MatchEndReason::Knockout,
    turns: 17,
    ratings: Some([
        RatingChange {
            before: 1_516,
            after: 1_500,
        },
        RatingChange {
            before: -2,
            after: 14,
        },
    ]),
};

pub const CANCELLED: MatchEnded = MatchEnded {
    winner: None,
    reason: MatchEndReason::Cancelled,
    ratings: None,
    ..ENDED
};

pub const HELLO: ServerHello = ServerHello {
    challenge_nonce: CHALLENGE,
    rules_digest: [0xBB; 32],
    server_time_ms: NOW_MS,
    expires_at_ms: EXPIRES_AT_MS,
    pow_difficulty: 12,
    supported_alg_mask: ALG_MASK_ED25519,
    server_version: Version {
        major: 3,
        minor: 4,
        patch: 5,
    },
    capabilities: 0,
};

pub const fn fault(code: ProtocolErrorCode, detail: ErrorDetail) -> ProtocolErrorFrame {
    ProtocolErrorFrame {
        code,
        detail,
        frame_kind: 0x07,
        retry_after_ms: 1_500,
    }
}

fn lobby_messages() -> TestResult<Vec<ServerMessage<'static>>> {
    let accepted = AuthAccepted {
        session_id: 1_234,
        server_time_ms: NOW_MS,
        resumable_match: Some(MATCH_ID),
        turn_duration_ms: 30_000,
        resume_window_ms: 60_000,
    };
    Ok(vec![
        ServerMessage::Hello(HELLO),
        ServerMessage::AuthAccepted(accepted),
        ServerMessage::AuthAccepted(AuthAccepted {
            resumable_match: None,
            ..accepted
        }),
        ServerMessage::Error(fault(
            ProtocolErrorCode::InvalidAction,
            ErrorDetail::Action(ActionFault::NotEnoughMp),
        )),
        ServerMessage::QueueStatus(QueueStatus {
            league: League::Vanilla,
            waiting_count: 14,
        }),
        ServerMessage::RoomCreated(RoomCreated {
            code: room_code()?,
            league: League::Untested,
        }),
        ServerMessage::Pong {
            seq: 0x0A0B_0C0D,
            server_time_ms: NOW_MS,
        },
        ServerMessage::RoomStatus(RoomStatus {
            players: 2,
            spectators: 300,
        }),
        ServerMessage::Notice(Notice {
            kind: NoticeKind::ScheduledShutdown,
            at_ms: NOW_MS,
        }),
    ])
}

fn match_messages() -> TestResult<Vec<ServerMessage<'static>>> {
    let status = |state| {
        ServerMessage::OpponentStatus(OpponentStatus {
            match_id: MATCH_ID,
            state,
        })
    };
    Ok(vec![
        ServerMessage::MatchStarted(started(0, &player_board()?)?),
        ServerMessage::MatchStarted(started(SPECTATOR_SIDE, &spectator_board()?)?),
        ServerMessage::OrdersAccepted {
            match_id: MATCH_ID,
            turn: 0x0203,
        },
        ServerMessage::TurnResolved(resolved(&player_board()?, &LOG)?),
        ServerMessage::TurnResolved(TurnResolved {
            next_deadline_ms: None,
            ..resolved(&spectator_board()?, &LOG)?
        }),
        ServerMessage::MatchEnded(ENDED),
        ServerMessage::MatchEnded(CANCELLED),
        status(OpponentState::OrdersReceived),
        status(OpponentState::Disconnected {
            resume_deadline_ms: NOW_MS,
        }),
        status(OpponentState::Returned),
        ServerMessage::RematchOffered { match_id: MATCH_ID },
        ServerMessage::SeedPublished {
            match_id: MATCH_ID,
            seed: SEED,
        },
    ])
}

pub fn server_messages() -> TestResult<Vec<ServerMessage<'static>>> {
    let mut messages = lobby_messages()?;
    messages.extend(match_messages()?);
    Ok(messages)
}

pub fn client_frames() -> TestResult<Vec<Vec<u8>>> {
    let frames = client_messages()?
        .iter()
        .map(client_frame)
        .collect::<Result<_, _>>()?;
    Ok(frames)
}

pub fn server_frames() -> TestResult<Vec<Vec<u8>>> {
    let frames = server_messages()?
        .iter()
        .map(server_frame)
        .collect::<Result<_, _>>()?;
    Ok(frames)
}
