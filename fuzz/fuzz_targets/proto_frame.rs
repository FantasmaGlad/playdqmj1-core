#![no_main]

use core::num::NonZeroU64;

use libfuzzer_sys::fuzz_target;
use playdqmj1_core::proto::{
    ALG_MASK_ED25519, AuthAccepted, AuthClaims, Board, ClientAuth, ClientMessage, ErrorDetail,
    Events, FighterStats, Incoming, KeyId, League, MAX_CLIENT_FRAME, MAX_LEVEL, MAX_POW_DIFFICULTY,
    MAX_SERVER_FRAME, MAX_SKILL_POINTS, MAX_STAT_VALUE, MAX_TENSION, MatchEndReason, MatchEnded,
    MatchStarted, MonsterOrigin, Nickname, Notice, NoticeKind, OpponentState, OpponentStatus,
    OrderList, PROTO_MAGIC, PlayerCard, ProtoError, ProtocolErrorCode, ProtocolErrorFrame,
    QueueJoin, QueueStatus, RatingChange, RoomCode, RoomCreate, RoomCreated, RoomJoin, RoomStatus,
    SPECTATOR_SIDE, ServerHello, ServerMessage, SignatureAlgorithm, SignatureVerifier, SkillGroup,
    SubmitOrders, Team, TeamMember, TurnResolved, Version, decode_client_frame,
    decode_server_frame, encode_client_frame, encode_server_frame, seed_commitment,
    verify_client_auth, verify_seed,
};
use playdqmj1_core::sim::{
    ActionKind, BattleOrder, BattleWinner, ChangeSource, Effect, EffectSet, FoeView, Inventory,
    ItemStack, LogEvent, LossCause, LostCause, MissCause, MonsterView, SideEffect, SideView,
    StageSet, StatKind, Traits, item_slot,
};

struct AcceptAllVerifier;

impl SignatureVerifier for AcceptAllVerifier {
    fn verify(
        &self,
        _alg: SignatureAlgorithm,
        _public_key: &[u8; 32],
        _message: &[u8],
        _signature: &[u8; 64],
    ) -> bool {
        true
    }
}

struct Source<'a>(&'a [u8]);

impl Source<'_> {
    fn array<const N: usize>(&mut self) -> [u8; N] {
        core::array::from_fn(|_| self.byte())
    }

    fn byte(&mut self) -> u8 {
        let Some((&first, rest)) = self.0.split_first() else {
            return 0;
        };
        self.0 = rest;
        first
    }

    fn below(&mut self, bound: u8) -> u8 {
        self.byte() % bound
    }

    fn flag(&mut self) -> bool {
        self.byte() & 1 == 1
    }

    fn word(&mut self) -> u16 {
        u16::from_le_bytes(self.array())
    }

    fn signed(&mut self) -> i16 {
        i16::from_le_bytes(self.array())
    }

    fn long(&mut self) -> u32 {
        u32::from_le_bytes(self.array())
    }

    fn wide(&mut self) -> u64 {
        u64::from_le_bytes(self.array())
    }

    fn stat(&mut self) -> u16 {
        self.word() % (MAX_STAT_VALUE + 1)
    }

    fn level(&mut self) -> u8 {
        self.below(MAX_LEVEL) + 1
    }

    fn slot(&mut self) -> u8 {
        [0, 1, 2, 4, 5, 6][usize::from(self.below(6))]
    }

    fn pick<T: Copy>(&mut self, values: &[T]) -> T {
        values[usize::from(self.byte()) % values.len()]
    }

    fn action(&mut self) -> ActionKind {
        match self.below(5) {
            0 => ActionKind::Attack,
            1 => ActionKind::Defend,
            2 => ActionKind::PsycheUp,
            3 => ActionKind::Skill(self.byte()),
            _ => ActionKind::Item(self.byte()),
        }
    }

    fn nickname(&mut self) -> Nickname {
        let letters: [u8; 16] = core::array::from_fn(|_| b'a' + self.below(26));
        let len = usize::from(self.below(16)) + 1;
        Nickname::parse(&letters[..len]).expect("letters form a nickname")
    }

    fn version(&mut self) -> Version {
        Version {
            major: self.word(),
            minor: self.word(),
            patch: self.word(),
        }
    }

    fn ascending(&mut self, max: usize) -> Vec<u8> {
        let mut ids: Vec<u8> = (0..max).map(|_| self.byte()).collect();
        ids.sort_unstable();
        ids.dedup();
        ids
    }

    fn origin(&mut self) -> MonsterOrigin {
        MonsterOrigin {
            species_id: self.word(),
            level: self.level(),
            synthesis: self.byte(),
            skill_groups: core::array::from_fn(|_| match self.byte() {
                0 => SkillGroup::default(),
                group => SkillGroup {
                    group,
                    points: self.below(MAX_SKILL_POINTS + 1),
                },
            }),
        }
    }

    fn member(&mut self) -> TeamMember {
        let mut stats = core::array::from_fn(|_| self.stat());
        stats[0] = stats[0].max(1);
        TeamMember {
            origin: self.origin(),
            weapon: self.byte(),
            traits: Traits::from_bits(self.long() & Traits::KNOWN).expect("known traits"),
            stats: FighterStats::from_array(stats),
        }
    }

    fn team(&mut self) -> Team {
        let members: Vec<TeamMember> = (0..=self.below(3)).map(|_| self.member()).collect();
        let held = usize::from(self.below(9));
        let stacks: Vec<ItemStack> = self
            .ascending(held)
            .into_iter()
            .map(|item_id| ItemStack {
                item_id,
                count: self.byte().max(1),
            })
            .collect();
        let items = Inventory::new(&stacks).expect("sorted stacks");
        Team::new(&members, items).expect("fields within bounds")
    }

    fn modifiers(&mut self) -> (StageSet, EffectSet) {
        let mut stages = StageSet::default();
        for &stat in StatKind::ALL {
            let level = self.pick(&[-2, -1, 0, 1, 2]);
            stages.set(stat, level, self.byte());
        }
        let mut effects = EffectSet::EMPTY;
        let present = self.long();
        for &effect in Effect::ALL {
            if present & (1 << effect.as_u8()) != 0 {
                effects.set(effect, self.byte(), self.byte());
            }
        }
        (stages, effects)
    }

    fn ally(&mut self, slot: u8) -> MonsterView {
        let max_hp = self.stat().max(1);
        let max_mp = self.stat();
        let (stages, effects) = self.modifiers();
        MonsterView {
            slot,
            species_id: self.word(),
            level: self.level(),
            hp: self.stat().min(max_hp),
            max_hp,
            mp: self.stat().min(max_mp),
            max_mp,
            attack: self.stat(),
            defense: self.stat(),
            agility: self.stat(),
            wisdom: self.stat(),
            learned_skill: self.flag().then(|| self.byte()),
            tension: self.below(MAX_TENSION + 1),
            stages,
            effects,
        }
    }

    fn foe(&mut self, slot: u8) -> FoeView {
        let (stages, effects) = self.modifiers();
        FoeView {
            slot,
            species_id: self.word(),
            alive: self.flag(),
            tension: self.below(MAX_TENSION + 1),
            stages: stages.without_turns(),
            effects: effects.without_turns(),
        }
    }

    fn slots(&mut self, side: u8) -> Vec<u8> {
        let present = self.below(7) + 1;
        (0..3)
            .filter(|index| present & (1 << index) != 0)
            .map(|index| 4 * side + index)
            .collect()
    }

    fn board(&mut self, viewer: u8) -> Board {
        let mut allies = Vec::new();
        let mut foes = Vec::new();
        for side in [0, 1] {
            for slot in self.slots(side) {
                if side == viewer {
                    allies.push(self.ally(slot));
                } else {
                    foes.push(self.foe(slot));
                }
            }
        }
        let sides = core::array::from_fn(|_| SideView {
            headwind: self.flag(),
            sealed: self.flag(),
            interceptor: self.flag().then(|| self.slot()),
        });
        Board::new(&allies, &foes, sides).expect("views within bounds")
    }

    fn event(&mut self) -> LogEvent {
        let actor = self.slot();
        let target = self.slot();
        let source = self.pick(ChangeSource::ALL);
        let effect = self.pick(Effect::ALL);
        match self.below(19) {
            0 => LogEvent::ActionStarted {
                actor,
                target,
                kind: self.action(),
            },
            1 => LogEvent::ActionLost {
                actor,
                cause: self.pick(LostCause::ALL),
            },
            2 => LogEvent::Damaged {
                target,
                amount: self.word(),
                source,
                critical: self.flag(),
            },
            3 => LogEvent::Missed {
                target,
                cause: self.pick(MissCause::ALL),
            },
            4 => LogEvent::Healed {
                target,
                amount: self.word(),
                source,
            },
            5 => LogEvent::MpChanged {
                target,
                delta: self.signed(),
                source,
            },
            6 => LogEvent::Reflected {
                from: actor,
                onto: target,
            },
            7 => LogEvent::EffectGained {
                target,
                effect,
                level: self.below(effect.max_level()) + 1,
            },
            8 => LogEvent::EffectLost {
                target,
                effect,
                cause: self.pick(LossCause::ALL),
            },
            9 => LogEvent::StageChanged {
                target,
                stat: self.pick(StatKind::ALL),
                level: self.pick(&[-2, -1, 0, 1, 2]),
            },
            10 => LogEvent::TensionChanged {
                target,
                stage: self.below(MAX_TENSION + 1),
            },
            11 => LogEvent::SideEffectChanged {
                side: self.below(2),
                effect: self.pick(SideEffect::ALL),
                active: self.flag(),
            },
            12 => LogEvent::ItemUsed {
                actor: item_slot(self.below(2)),
                item_id: self.byte(),
                consumed: self.flag(),
            },
            13 => LogEvent::ScoutAttempted {
                target,
                chance_bp: self.word() % 10_001,
                succeeded: self.flag(),
            },
            14 => LogEvent::Fainted { target },
            15 => LogEvent::Revived { target },
            16 => LogEvent::Left { target },
            17 => LogEvent::TurnEnded { turn: self.word() },
            _ => LogEvent::BattleEnded {
                winner: self.winner(),
            },
        }
    }

    fn winner(&mut self) -> BattleWinner {
        self.pick(&[
            BattleWinner::Side(0),
            BattleWinner::Side(1),
            BattleWinner::Draw,
        ])
    }

    fn auth(&mut self) -> ClientAuth {
        let public_key = self.array();
        ClientAuth {
            claims: AuthClaims {
                alg: SignatureAlgorithm::Ed25519,
                key_id: KeyId::derive(SignatureAlgorithm::Ed25519, &public_key),
                public_key,
                client_nonce: self.array(),
                pow_nonce: self.wide(),
                nickname: self.nickname(),
                client_version: self.version(),
                capabilities: self.long(),
            },
            signature: self.array(),
        }
    }

    fn orders(&mut self) -> OrderList {
        let orders: Vec<BattleOrder> = (0..=self.below(4))
            .map(|_| {
                let kind = self.action();
                let actor = match kind {
                    ActionKind::Item(_) => item_slot(self.below(2)),
                    _ => self.slot(),
                };
                BattleOrder {
                    actor,
                    target: self.slot(),
                    kind,
                }
            })
            .collect();
        OrderList::new(&orders).expect("orders on real slots")
    }

    fn client_message(&mut self) -> ClientMessage {
        let league = self.pick(League::ALL);
        let code = RoomCode::from_u32_entropy(self.long());
        let match_id = self.wide();
        match self.below(11) {
            0 => ClientMessage::Auth(self.auth()),
            1 => ClientMessage::QueueJoin(QueueJoin {
                league,
                team: self.team(),
            }),
            2 => ClientMessage::QueueLeave,
            3 => ClientMessage::RoomCreate(RoomCreate {
                league,
                allow_spectators: self.flag(),
                team: self.team(),
            }),
            4 => ClientMessage::RoomJoin(RoomJoin {
                code,
                team: self.flag().then(|| self.team()),
            }),
            5 => ClientMessage::RoomLeave,
            6 => ClientMessage::SubmitOrders(SubmitOrders {
                match_id,
                turn: self.word(),
                orders: self.orders(),
            }),
            7 => ClientMessage::Forfeit { match_id },
            8 => ClientMessage::Ping { seq: self.long() },
            9 => ClientMessage::Resume { match_id },
            _ => ClientMessage::Rematch { match_id },
        }
    }

    fn fault(&mut self) -> ProtocolErrorFrame {
        let code = self.pick(ProtocolErrorCode::ALL);
        let detail = u16::from(self.below(9)) + 1;
        ProtocolErrorFrame {
            code,
            detail: ErrorDetail::from_raw(code, detail).expect("listed detail"),
            frame_kind: self.byte(),
            retry_after_ms: self.long(),
        }
    }

    fn started(&mut self) -> MatchStarted {
        let your_side = self.below(SPECTATOR_SIDE + 1);
        MatchStarted {
            match_id: self.wide(),
            league: self.pick(League::ALL),
            ranked: self.flag(),
            your_side,
            resumed: self.flag(),
            turn: self.word(),
            deadline_ms: self.wide(),
            seed_commitment: self.array(),
            players: core::array::from_fn(|_| PlayerCard {
                nickname: self.nickname(),
                key_id: KeyId(self.array()),
                rating: self.signed(),
                ranked: self.flag(),
            }),
            board: self.board(your_side),
        }
    }

    fn ended(&mut self) -> MatchEnded {
        let reason = self.pick(MatchEndReason::ALL);
        let finished = reason != MatchEndReason::Cancelled;
        let rated = finished && self.flag();
        MatchEnded {
            match_id: self.wide(),
            winner: finished.then(|| self.winner()),
            reason,
            turns: self.word(),
            seed: self.array(),
            ratings: rated.then(|| {
                core::array::from_fn(|_| RatingChange {
                    before: self.signed(),
                    after: self.signed(),
                })
            }),
        }
    }

    fn hello(&mut self) -> ServerHello {
        ServerHello {
            challenge_nonce: self.array(),
            rules_digest: self.array(),
            server_time_ms: self.wide(),
            expires_at_ms: self.wide(),
            pow_difficulty: self.below(MAX_POW_DIFFICULTY + 1),
            supported_alg_mask: ALG_MASK_ED25519,
            server_version: self.version(),
            capabilities: self.long(),
        }
    }

    fn accepted(&mut self) -> AuthAccepted {
        AuthAccepted {
            session_id: self.wide(),
            server_time_ms: self.wide(),
            resumable_match: self.flag().then(|| self.wide()),
            turn_duration_ms: self.long(),
            resume_window_ms: self.long(),
        }
    }

    fn opponent(&mut self) -> OpponentState {
        match self.below(3) {
            0 => OpponentState::OrdersReceived,
            1 => OpponentState::Disconnected {
                resume_deadline_ms: self.wide(),
            },
            _ => OpponentState::Returned,
        }
    }

    fn server_message<'b>(&mut self, log: &'b mut Vec<LogEvent>) -> ServerMessage<'b> {
        let league = self.pick(League::ALL);
        let match_id = self.wide();
        let time = self.wide();
        match self.below(14) {
            0 => ServerMessage::Hello(self.hello()),
            1 => ServerMessage::AuthAccepted(self.accepted()),
            2 => ServerMessage::Error(self.fault()),
            3 => ServerMessage::QueueStatus(QueueStatus {
                league,
                waiting_count: self.long(),
            }),
            4 => ServerMessage::RoomCreated(RoomCreated {
                code: RoomCode::from_u32_entropy(self.long()),
                league,
            }),
            5 => ServerMessage::MatchStarted(self.started()),
            6 => ServerMessage::OrdersAccepted {
                match_id,
                turn: self.word(),
            },
            7 => {
                let viewer = self.below(SPECTATOR_SIDE + 1);
                let board = self.board(viewer);
                let turn = self.word();
                let turn_digest = self.array();
                log.extend((0..self.word() % 641).map(|_| self.event()));
                ServerMessage::TurnResolved(TurnResolved {
                    match_id,
                    turn,
                    turn_digest,
                    next_deadline_ms: NonZeroU64::new(time),
                    board,
                    events: Events::new(log),
                })
            }
            8 => ServerMessage::MatchEnded(self.ended()),
            9 => ServerMessage::Pong {
                seq: self.long(),
                server_time_ms: time,
            },
            10 => ServerMessage::OpponentStatus(OpponentStatus {
                match_id,
                state: self.opponent(),
            }),
            11 => ServerMessage::RoomStatus(RoomStatus {
                players: self.below(3),
                spectators: self.word(),
            }),
            12 => ServerMessage::Notice(Notice {
                kind: NoticeKind::ScheduledShutdown,
                at_ms: time,
            }),
            _ => ServerMessage::RematchOffered { match_id },
        }
    }
}

fn check_client(message: &ClientMessage) -> Vec<u8> {
    let mut out = [0u8; MAX_CLIENT_FRAME];
    let len = encode_client_frame(message, &mut out).expect("valid message must encode");
    assert_eq!(
        decode_client_frame(&out[..len]),
        Ok(Incoming::Message(*message))
    );
    if let ClientMessage::Auth(auth) = message {
        let _ = verify_client_auth(&[0x5A; 32], 1_750_000_000_000, 4, auth, &AcceptAllVerifier);
    }
    out[..len].to_vec()
}

fn check_server(message: &ServerMessage<'_>) -> Vec<u8> {
    let mut out = [0u8; MAX_SERVER_FRAME];
    let len = encode_server_frame(message, &mut out).expect("valid message must encode");
    assert_eq!(
        decode_server_frame(&out[..len]),
        Ok(Incoming::Message(*message))
    );
    if let ServerMessage::MatchEnded(ended) = message {
        let commitment = seed_commitment(ended.match_id, &ended.seed);
        assert_eq!(
            verify_seed(ended.match_id, &ended.seed, &commitment),
            Ok(())
        );
    }
    out[..len].to_vec()
}

fn check_bytes(data: &[u8]) {
    if let Ok(Incoming::Message(message)) = decode_client_frame(data) {
        assert_eq!(check_client(&message), data);
    }
    match decode_server_frame(data) {
        Ok(Incoming::Message(ServerMessage::Hello(hello)))
            if hello.supported_alg_mask != ALG_MASK_ED25519 =>
        {
            assert_ne!(hello.supported_alg_mask & ALG_MASK_ED25519, 0);
            assert_eq!(
                encode_server_frame(&ServerMessage::Hello(hello), &mut [0; MAX_SERVER_FRAME]),
                Err(ProtoError::InvalidAlgMask(hello.supported_alg_mask))
            );
        }
        Ok(Incoming::Message(message)) => assert_eq!(check_server(&message), data),
        _ => {}
    }
}

fuzz_target!(|data: &[u8]| {
    if data.starts_with(&PROTO_MAGIC) {
        check_bytes(data);
        return;
    }
    let mut source = Source(data);
    let at = usize::from(source.word());
    let value = source.byte();
    let mut frame = if source.flag() {
        check_client(&source.client_message())
    } else {
        check_server(&source.server_message(&mut Vec::new()))
    };
    let at = at % frame.len();
    frame[at] = value;
    check_bytes(&frame);
});
