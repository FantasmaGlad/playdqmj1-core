use playdqmj1_proto::{
    AuthClaims, Board, ClientAuth, ClientMessage, FRAME_HEADER_LEN, FighterStats, Incoming, League,
    MAX_CLIENT_PAYLOAD, MAX_LEVEL, MAX_SERVER_PAYLOAD, MAX_SKILL_POINTS, MAX_STAT_VALUE,
    MAX_TENSION, MatchStarted, MonsterOrigin, Nickname, OrderList, PlayerCard, QueueJoin,
    RoomCreate, RoomJoin, SPECTATOR_SIDE, ServerMessage, SkillGroup, SubmitOrders, Team,
    TeamMember, decode_client_frame, decode_server_frame,
};
use playdqmj1_sim::{
    ActionKind, BattleOrder, ChangeSource, Effect, EffectSet, FoeView, Inventory, ItemStack,
    LogEvent, MAX_EFFECT_TURNS, MAX_ITEM_STACKS, MAX_LOG_EVENTS, MonsterView, STAGE_LIMIT,
    SideView, StageSet, StatKind, Traits,
};

use crate::fixture::{
    MATCH_ID, SIGNATURE, TestResult, claims, client_frame, resolved, room_code, server_frame,
    server_frames, started,
};

const LONGEST_NAME: &str = "0123456789abcdef";

fn largest_team() -> TestResult<Team> {
    let stacks: Vec<ItemStack> = (0..=u8::MAX)
        .rev()
        .take(MAX_ITEM_STACKS)
        .rev()
        .map(|item_id| ItemStack {
            item_id,
            count: u8::MAX,
        })
        .collect();
    let skill = SkillGroup {
        group: u8::MAX,
        points: MAX_SKILL_POINTS,
    };
    let member = TeamMember {
        origin: MonsterOrigin {
            species_id: u16::MAX,
            level: MAX_LEVEL,
            synthesis: u8::MAX,
            skill_groups: [skill; 3],
        },
        weapon: u8::MAX,
        traits: Traits::from_bits(Traits::KNOWN).ok_or("known traits")?,
        stats: FighterStats::from_array([MAX_STAT_VALUE; 6]),
    };
    Ok(Team::new(&[member; 3], Inventory::new(&stacks)?)?)
}

fn largest_modifiers() -> (StageSet, EffectSet) {
    let mut stages = StageSet::default();
    for &stat in StatKind::ALL {
        stages.set(stat, -STAGE_LIMIT, MAX_EFFECT_TURNS);
    }
    let mut effects = EffectSet::EMPTY;
    for &effect in Effect::ALL {
        effects.set(effect, effect.max_level(), MAX_EFFECT_TURNS);
    }
    (stages, effects)
}

fn largest_foe(slot: u8) -> FoeView {
    let (stages, effects) = largest_modifiers();
    FoeView {
        slot,
        species_id: u16::MAX,
        alive: true,
        tension: MAX_TENSION,
        stages: stages.without_turns(),
        effects: effects.without_turns(),
    }
}

fn largest_ally(slot: u8) -> MonsterView {
    let (stages, effects) = largest_modifiers();
    MonsterView {
        slot,
        species_id: u16::MAX,
        level: MAX_LEVEL,
        hp: MAX_STAT_VALUE,
        max_hp: MAX_STAT_VALUE,
        mp: MAX_STAT_VALUE,
        max_mp: MAX_STAT_VALUE,
        attack: MAX_STAT_VALUE,
        defense: MAX_STAT_VALUE,
        agility: MAX_STAT_VALUE,
        wisdom: MAX_STAT_VALUE,
        learned_skill: Some(u8::MAX),
        tension: MAX_TENSION,
        stages,
        effects,
    }
}

const FULL_SIDE: SideView = SideView {
    headwind: true,
    sealed: true,
    interceptor: Some(6),
};

fn largest_player_board() -> TestResult<Board> {
    Ok(Board::new(
        &[4, 5, 6].map(largest_ally),
        &[0, 1, 2].map(largest_foe),
        [FULL_SIDE; 2],
    )?)
}

fn largest_spectator_board() -> TestResult<Board> {
    Ok(Board::new(
        &[],
        &[0, 1, 2, 4, 5, 6].map(largest_foe),
        [FULL_SIDE; 2],
    )?)
}

fn largest_client_messages() -> TestResult<Vec<ClientMessage>> {
    let team = largest_team()?;
    let cast = |actor| BattleOrder {
        actor,
        target: 6,
        kind: ActionKind::Skill(u8::MAX),
    };
    let give = BattleOrder {
        actor: 7,
        target: 6,
        kind: ActionKind::Item(u8::MAX),
    };
    let claims = AuthClaims {
        nickname: Nickname::from_str_checked(LONGEST_NAME)?,
        ..claims()?
    };
    let league = League::Untested;
    Ok(vec![
        ClientMessage::Auth(ClientAuth {
            claims,
            signature: SIGNATURE,
        }),
        ClientMessage::QueueJoin(QueueJoin { league, team }),
        ClientMessage::RoomCreate(RoomCreate {
            league,
            allow_spectators: true,
            team,
        }),
        ClientMessage::RoomJoin(RoomJoin {
            code: room_code()?,
            team: Some(team),
        }),
        ClientMessage::SubmitOrders(SubmitOrders {
            match_id: u64::MAX,
            turn: u16::MAX,
            orders: OrderList::new(&[cast(4), cast(5), cast(6), give])?,
        }),
        ClientMessage::Forfeit { match_id: MATCH_ID },
    ])
}

#[test]
fn client_limit_is_the_largest_client_payload() -> TestResult {
    let mut sizes = Vec::new();
    for message in largest_client_messages()? {
        let bytes = client_frame(&message)?;
        assert_eq!(decode_client_frame(&bytes)?, Incoming::Message(message));
        sizes.push(bytes.len() - FRAME_HEADER_LEN);
    }
    assert_eq!(sizes, [164, 100, 101, 106, 23, 8]);
    assert_eq!(sizes.iter().max(), Some(&MAX_CLIENT_PAYLOAD));
    Ok(())
}

#[test]
fn server_limit_is_the_largest_server_payload() -> TestResult {
    let hit = LogEvent::Damaged {
        target: 6,
        amount: u16::MAX,
        source: ChangeSource::Trait,
        critical: true,
    };
    let log = [hit; MAX_LOG_EVENTS];
    let card = PlayerCard {
        nickname: Nickname::from_str_checked(LONGEST_NAME)?,
        ..started(1, &largest_player_board()?)?.players[0]
    };
    let with_long_names = |side, board: &Board| -> TestResult<ServerMessage<'static>> {
        Ok(ServerMessage::MatchStarted(MatchStarted {
            players: [card; 2],
            ..started(side, board)?
        }))
    };
    let largest = [
        ServerMessage::TurnResolved(resolved(&largest_player_board()?, &log)?),
        ServerMessage::TurnResolved(resolved(&largest_spectator_board()?, &log)?),
        with_long_names(1, &largest_player_board()?)?,
        with_long_names(SPECTATOR_SIDE, &largest_spectator_board()?)?,
    ];
    let mut sizes = Vec::new();
    for message in largest {
        let bytes = server_frame(&message)?;
        assert_eq!(decode_server_frame(&bytes)?, Incoming::Message(message));
        sizes.push(bytes.len() - FRAME_HEADER_LEN);
    }
    assert_eq!(sizes, [2_874, 2_820, 412, 358]);
    assert_eq!(sizes.iter().max(), Some(&MAX_SERVER_PAYLOAD));
    for bytes in server_frames()? {
        assert!(bytes.len() - FRAME_HEADER_LEN < MAX_SERVER_PAYLOAD);
    }
    Ok(())
}
