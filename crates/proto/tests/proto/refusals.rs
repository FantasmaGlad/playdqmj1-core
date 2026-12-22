use playdqmj1_proto::{
    ALG_MASK_ED25519, ActionFault, Board, ClientMessage, ErrorDetail, FRAME_HEADER_LEN,
    FighterStats, Incoming, MatchEndReason, MatchEnded, MonsterOrigin, OrderList, ProtoError,
    ProtocolErrorCode, RoomStatus, ServerHello, ServerMessage, SkillGroup, Team, TeamFault,
    TeamMember, decode_client_frame, decode_server_frame,
};
use playdqmj1_sim::{
    ActionKind, BattleOrder, BattleWinner, Effect, EffectSet, FoeView, MAX_EFFECT_TURNS,
    MonsterView, SideView, StageSet, StatKind, item_slot,
};

use crate::fixture::{
    CANCELLED, ENDED, HELLO, ORDERS, SIDES, TestResult, ally, client_frames, fallen_foe, fault,
    foe, items, member, player_board, resolved, server_frame, server_frames, spectator_board,
    started,
};

fn patched(frame: &[u8], offset: usize, value: u8) -> Vec<u8> {
    let mut bytes = frame.to_vec();
    bytes[FRAME_HEADER_LEN + offset] = value;
    bytes
}

fn assert_client_refusals(frame: &[u8], cases: &[(usize, u8, ProtoError)]) {
    for &(offset, value, error) in cases {
        let bytes = patched(frame, offset, value);
        assert_eq!(decode_client_frame(&bytes), Err(error), "{offset} {value}");
    }
}

fn assert_server_refusals(frame: &[u8], cases: &[(usize, u8, ProtoError)]) {
    for &(offset, value, error) in cases {
        let bytes = patched(frame, offset, value);
        assert_eq!(decode_server_frame(&bytes), Err(error), "{offset} {value}");
    }
}

#[test]
fn team_fields_out_of_range_are_refused() -> TestResult {
    let origin = ProtoError::InvalidOrigin { index: 0 };
    let stats = ProtoError::InvalidStats { index: 0 };
    let size = |count| ProtoError::InvalidTeamSize { count, max: 3 };
    assert_client_refusals(
        &client_frames()?[1],
        &[
            (0, 0, ProtoError::InvalidLeague(0)),
            (0, 3, ProtoError::InvalidLeague(3)),
            (1, 0, size(0)),
            (1, 4, size(4)),
            (4, 0, origin),
            (4, 100, origin),
            (7, 101, origin),
            (11, 1, origin),
            (16, 0x09, ProtoError::InvalidTraits(0x0900_0008)),
            (18, 0x28, stats),
            (20, 0x28, stats),
            (22, 0x28, stats),
            (24, 0x28, stats),
            (26, 0x28, stats),
            (28, 0x28, stats),
            (29, 9, ProtoError::InvalidInventory),
            (31, 0, ProtoError::InvalidInventory),
            (32, 5, ProtoError::InvalidInventory),
        ],
    );
    Ok(())
}

#[test]
fn team_constructor_applies_the_same_bounds() -> TestResult {
    let valid = member()?;
    let stock = items()?;
    let build = |members: &[TeamMember]| Team::new(members, stock);
    assert!(matches!(
        build(&[]),
        Err(ProtoError::InvalidTeamSize { count: 0, .. })
    ));
    assert!(matches!(
        build(&[valid; 4]),
        Err(ProtoError::InvalidTeamSize { count: 4, .. })
    ));
    let without_hp = TeamMember {
        stats: FighterStats {
            max_hp: 0,
            ..valid.stats
        },
        ..valid
    };
    assert_eq!(
        build(&[valid, valid, without_hp]),
        Err(ProtoError::InvalidStats { index: 2 })
    );
    let points_without_group = TeamMember {
        origin: MonsterOrigin {
            skill_groups: [SkillGroup {
                group: 0,
                points: 1,
            }; 3],
            ..valid.origin
        },
        ..valid
    };
    assert_eq!(
        build(&[valid, points_without_group]),
        Err(ProtoError::InvalidOrigin { index: 1 })
    );
    let team = build(&[valid; 3])?;
    assert_eq!(team.members(), [valid; 3]);
    assert_eq!(team.items(), &stock);
    Ok(())
}

#[test]
fn client_requests_out_of_range_are_refused() -> TestResult {
    let frames = client_frames()?;
    let count = |count| ProtoError::InvalidOrderCount { count, max: 4 };
    assert_client_refusals(
        &frames[0],
        &[
            (0, 0, ProtoError::InvalidAlgorithm(0)),
            (0, 2, ProtoError::InvalidAlgorithm(2)),
            (73, 0, ProtoError::InvalidNickname),
            (73, 17, ProtoError::InvalidNickname),
            (74, b' ', ProtoError::InvalidNickname),
            (75, 0x0A, ProtoError::InvalidNickname),
            (75, 0xFF, ProtoError::InvalidNickname),
        ],
    );
    assert_client_refusals(&frames[3], &[(1, 2, ProtoError::InvalidBool(2))]);
    assert_client_refusals(
        &frames[4],
        &[
            (0, b'0', ProtoError::InvalidRoomCode),
            (6, 0, ProtoError::InvalidRoomRole(0)),
            (6, 3, ProtoError::InvalidRoomRole(3)),
        ],
    );
    assert_client_refusals(
        &frames[7],
        &[
            (10, 0, count(0)),
            (10, 5, count(5)),
            (11, 3, ProtoError::InvalidSlot(3)),
            (11, 7, ProtoError::InvalidSlot(7)),
            (11, 8, ProtoError::InvalidSlot(8)),
            (18, 0, ProtoError::InvalidSlot(0)),
            (18, 6, ProtoError::InvalidSlot(6)),
            (18, 11, ProtoError::InvalidSlot(11)),
            (19, 4 << 3 | 3, ProtoError::InvalidSlot(3)),
            (12, 3, ProtoError::InvalidSlot(3)),
            (12, 5 << 3, ProtoError::InvalidActionKind(5)),
            (12, 1 << 6, ProtoError::InvalidActionKind(8)),
            (12, 1 << 7, ProtoError::InvalidActionKind(16)),
        ],
    );
    Ok(())
}

#[test]
fn order_lists_hold_one_to_four_orders_on_real_slots() {
    let first = ORDERS[0];
    assert_eq!(
        OrderList::new(&ORDERS).as_ref().map(OrderList::as_slice),
        Ok(&ORDERS[..])
    );
    for count in [0, 5, 300] {
        assert_eq!(
            OrderList::new(&vec![first; count]),
            Err(ProtoError::InvalidOrderCount { count, max: 4 })
        );
    }
    for order in [
        BattleOrder { actor: 3, ..first },
        BattleOrder { target: 3, ..first },
    ] {
        assert_eq!(OrderList::new(&[order]), Err(ProtoError::InvalidSlot(3)));
    }
}

#[test]
fn the_item_slot_gives_items_and_nothing_else() {
    let order = |actor, kind| BattleOrder {
        actor,
        target: 1,
        kind,
    };
    for actor in 0..=u8::MAX {
        let refused = Err(ProtoError::InvalidSlot(actor));
        let given = [order(actor, ActionKind::Item(5))];
        let list = OrderList::new(&given);
        if [item_slot(0), item_slot(1)].contains(&actor) {
            assert_eq!(list.as_ref().map(OrderList::as_slice), Ok(&given[..]));
            for kind in [
                ActionKind::Attack,
                ActionKind::Defend,
                ActionKind::PsycheUp,
                ActionKind::Skill(5),
            ] {
                assert_eq!(OrderList::new(&[order(actor, kind)]), refused);
            }
        } else {
            assert_eq!(list, refused);
        }
    }
}

#[test]
fn lobby_answers_out_of_range_are_refused() -> TestResult {
    let frames = server_frames()?;
    assert_server_refusals(
        &frames[0],
        &[
            (80, 33, ProtoError::InvalidPowDifficulty(33)),
            (81, 0, ProtoError::InvalidAlgMask(0)),
            (81, 2, ProtoError::InvalidAlgMask(2)),
            (81, 0xFE, ProtoError::InvalidAlgMask(0xFE)),
        ],
    );
    assert_server_refusals(&frames[1], &[(16, 2, ProtoError::InvalidBool(2))]);
    assert_server_refusals(
        &frames[3],
        &[
            (0, 0, ProtoError::InvalidErrorCode(0)),
            (0, 15, ProtoError::InvalidErrorCode(15)),
            (1, 0, ProtoError::InvalidErrorDetail(0)),
            (1, 10, ProtoError::InvalidErrorDetail(10)),
            (2, 1, ProtoError::InvalidErrorDetail(0x0107)),
        ],
    );
    assert_server_refusals(&frames[4], &[(0, 3, ProtoError::InvalidLeague(3))]);
    assert_server_refusals(&frames[5], &[(1, b'I', ProtoError::InvalidRoomCode)]);
    assert_server_refusals(&frames[7], &[(0, 3, ProtoError::InvalidRoomStatus(3))]);
    assert_server_refusals(
        &frames[8],
        &[
            (0, 0, ProtoError::InvalidNotice(0)),
            (0, 2, ProtoError::InvalidNotice(2)),
        ],
    );
    Ok(())
}

#[test]
fn a_client_keeps_the_algorithms_it_does_not_know() -> TestResult {
    let frame = &server_frames()?[0];
    for mask in (0..=u8::MAX).filter(|mask| mask & ALG_MASK_ED25519 != 0) {
        let hello = ServerHello {
            supported_alg_mask: mask,
            ..HELLO
        };
        assert_eq!(
            decode_server_frame(&patched(frame, 81, mask)),
            Ok(Incoming::Message(ServerMessage::Hello(hello)))
        );
        if mask != ALG_MASK_ED25519 {
            assert_eq!(
                server_frame(&ServerMessage::Hello(hello)),
                Err(ProtoError::InvalidAlgMask(mask))
            );
        }
    }
    Ok(())
}

#[test]
fn match_frames_out_of_range_are_refused() -> TestResult {
    let frames = server_frames()?;
    assert_server_refusals(
        &frames[9],
        &[
            (8, 0, ProtoError::InvalidLeague(0)),
            (9, 2, ProtoError::InvalidBool(2)),
            (10, 1, ProtoError::InvalidSide(1)),
            (10, 2, ProtoError::InvalidSide(2)),
            (10, 3, ProtoError::InvalidSide(3)),
            (11, 2, ProtoError::InvalidBool(2)),
        ],
    );
    assert_server_refusals(&frames[10], &[(10, 0, ProtoError::InvalidSide(0))]);
    assert_server_refusals(
        &frames[14],
        &[
            (8, 3, ProtoError::InvalidOutcome),
            (8, 4, ProtoError::InvalidSide(4)),
            (9, 0, ProtoError::InvalidMatchEndReason(0)),
            (9, 6, ProtoError::InvalidOutcome),
            (9, 7, ProtoError::InvalidMatchEndReason(7)),
            (44, 2, ProtoError::InvalidBool(2)),
        ],
    );
    assert_server_refusals(
        &frames[15],
        &[
            (8, 0, ProtoError::InvalidOutcome),
            (8, 2, ProtoError::InvalidOutcome),
            (9, 1, ProtoError::InvalidOutcome),
        ],
    );
    assert_server_refusals(
        &frames[16],
        &[
            (8, 0, ProtoError::InvalidOpponentState(0)),
            (8, 4, ProtoError::InvalidOpponentState(4)),
        ],
    );
    Ok(())
}

#[test]
fn cancelled_matches_have_no_winner_and_no_ratings() -> TestResult {
    let refused = [
        MatchEnded {
            ratings: ENDED.ratings,
            ..CANCELLED
        },
        MatchEnded {
            winner: Some(BattleWinner::Draw),
            ..CANCELLED
        },
        MatchEnded {
            reason: MatchEndReason::Cancelled,
            ..ENDED
        },
        MatchEnded {
            winner: None,
            ..ENDED
        },
    ];
    for ended in refused {
        assert_eq!(
            server_frame(&ServerMessage::MatchEnded(ended)),
            Err(ProtoError::InvalidOutcome)
        );
    }
    let mut frame = server_frame(&ServerMessage::MatchEnded(ENDED))?;
    frame[FRAME_HEADER_LEN + 8] = 3;
    frame[FRAME_HEADER_LEN + 9] = 6;
    assert_eq!(decode_server_frame(&frame), Err(ProtoError::InvalidOutcome));
    Ok(())
}

#[test]
fn inconsistent_messages_are_not_encoded() -> TestResult {
    let mismatched = fault(
        ProtocolErrorCode::InvalidTeam,
        ErrorDetail::Action(ActionFault::EmptySlot),
    );
    let untyped = fault(ProtocolErrorCode::InvalidAction, ErrorDetail::Other(2));
    let misplaced = fault(
        ProtocolErrorCode::RoomFull,
        ErrorDetail::Team(TeamFault::Size),
    );
    let cases = [
        (
            ServerMessage::Hello(ServerHello {
                pow_difficulty: 33,
                ..HELLO
            }),
            ProtoError::InvalidPowDifficulty(33),
        ),
        (
            ServerMessage::Hello(ServerHello {
                supported_alg_mask: 0,
                ..HELLO
            }),
            ProtoError::InvalidAlgMask(0),
        ),
        (
            ServerMessage::RoomStatus(RoomStatus {
                players: 3,
                spectators: 0,
            }),
            ProtoError::InvalidRoomStatus(3),
        ),
        (
            ServerMessage::MatchStarted(started(1, &player_board()?)?),
            ProtoError::InvalidSide(1),
        ),
        (
            ServerMessage::MatchStarted(started(0, &spectator_board()?)?),
            ProtoError::InvalidSide(0),
        ),
        (
            ServerMessage::MatchEnded(MatchEnded {
                winner: Some(BattleWinner::Side(2)),
                ..ENDED
            }),
            ProtoError::InvalidSide(2),
        ),
        (
            ServerMessage::Error(mismatched),
            ProtoError::InvalidErrorDetail(2),
        ),
        (
            ServerMessage::Error(untyped),
            ProtoError::InvalidErrorDetail(2),
        ),
        (
            ServerMessage::Error(misplaced),
            ProtoError::InvalidErrorDetail(1),
        ),
    ];
    for (message, error) in cases {
        assert_eq!(server_frame(&message), Err(error));
    }
    Ok(())
}

#[test]
fn boards_show_each_slot_once_and_only_own_views_to_a_player() {
    let refuse = |allies: &[MonsterView], foes: &[FoeView], error| {
        assert_eq!(Board::new(allies, foes, SIDES), Err(error));
    };
    refuse(&[ally(1), ally(0)], &[], ProtoError::InvalidBoard);
    refuse(&[ally(0), ally(0)], &[], ProtoError::InvalidBoard);
    refuse(&[ally(0), ally(4)], &[], ProtoError::InvalidBoard);
    refuse(&[ally(0)], &[foe(1)], ProtoError::InvalidBoard);
    refuse(&[ally(4)], &[foe(0), foe(5)], ProtoError::InvalidBoard);
    refuse(&[], &[foe(5), foe(4)], ProtoError::InvalidBoard);
    refuse(&[ally(3)], &[], ProtoError::InvalidSlot(3));
    refuse(&[], &[foe(7)], ProtoError::InvalidSlot(7));
    refuse(&[], &[foe(8)], ProtoError::InvalidSlot(8));
    let outside = SideView {
        interceptor: Some(3),
        ..SideView::default()
    };
    assert_eq!(
        Board::new(&[], &[], [SIDES[0], outside]),
        Err(ProtoError::InvalidSlot(3))
    );
}

#[test]
fn views_out_of_range_are_refused() {
    let base = ally(1);
    let too_big = 10_000;
    let monsters = [
        MonsterView { level: 0, ..base },
        MonsterView { level: 100, ..base },
        MonsterView {
            hp: 501,
            max_hp: 500,
            ..base
        },
        MonsterView {
            hp: 0,
            max_hp: 0,
            ..base
        },
        MonsterView {
            max_hp: too_big,
            ..base
        },
        MonsterView {
            mp: 121,
            max_mp: 120,
            ..base
        },
        MonsterView {
            max_mp: too_big,
            ..base
        },
        MonsterView {
            attack: too_big,
            ..base
        },
        MonsterView {
            defense: too_big,
            ..base
        },
        MonsterView {
            agility: too_big,
            ..base
        },
        MonsterView {
            wisdom: too_big,
            ..base
        },
        MonsterView { tension: 5, ..base },
    ];
    for view in monsters {
        assert_eq!(
            Board::new(&[view], &[], SIDES),
            Err(ProtoError::InvalidView { slot: 1 })
        );
    }
    let tense = FoeView {
        tension: 5,
        ..foe(2)
    };
    assert_eq!(
        Board::new(&[], &[tense], SIDES),
        Err(ProtoError::InvalidView { slot: 2 })
    );
}

#[test]
fn public_views_never_count_the_turns_left() -> TestResult {
    let mut effects = EffectSet::EMPTY;
    effects.set(Effect::Sleep, 1, 1);
    let mut stages = StageSet::default();
    stages.set(StatKind::Attack, -2, 1);
    let counting = [
        FoeView {
            effects,
            ..fallen_foe(4)
        },
        FoeView {
            stages,
            ..fallen_foe(4)
        },
    ];
    for view in counting {
        let refused = Err(ProtoError::InvalidView { slot: 4 });
        assert_eq!(Board::new(&[ally(0)], &[view], SIDES), refused);
        assert_eq!(Board::new(&[], &[view], SIDES), refused);
        let silent = FoeView {
            effects: view.effects.without_turns(),
            stages: view.stages.without_turns(),
            ..view
        };
        let board = Board::new(&[], &[silent], SIDES)?;
        let frame = server_frame(&ServerMessage::TurnResolved(resolved(&board, &[])))?;
        let counter = frame.len() - FRAME_HEADER_LEN - 3;
        let shown = frame[FRAME_HEADER_LEN + counter];
        for turns in 1..=MAX_EFFECT_TURNS {
            assert_server_refusals(
                &frame,
                &[(counter, shown | turns, ProtoError::InvalidView { slot: 4 })],
            );
        }
    }
    Ok(())
}

#[test]
fn board_bytes_out_of_range_are_refused() -> TestResult {
    let bare = Board::new(&[], &[fallen_foe(0)], SIDES)?;
    let frame = server_frame(&ServerMessage::TurnResolved(resolved(&bare, &[])))?;
    let view = ProtoError::InvalidView { slot: 0 };
    assert_server_refusals(
        &frame,
        &[
            (27, 1 << 3, ProtoError::InvalidSlot(3)),
            (27, 1 << 7, ProtoError::InvalidSlot(7)),
            (28, 1 << 3, ProtoError::InvalidSideFlags(1 << 3)),
            (28, 4 | 3 << 3, ProtoError::InvalidSlot(3)),
            (29, 4 | 1 << 6, ProtoError::InvalidSlot(8)),
            (32, 5, view),
            (32, 1 << 4, view),
            (32, 1 << 7, view),
            (36, 1 << 7, ProtoError::InvalidModifiers),
        ],
    );
    let marked = Board::new(&[ally(0)], &[foe(4)], SIDES)?;
    let frame = server_frame(&ServerMessage::TurnResolved(resolved(&marked, &[])))?;
    assert_server_refusals(&frame, &[(49, 8 | 5, view), (49, 1 << 4 | 8, view)]);
    let modifiers = [
        (55, 0x00),
        (55, 0x05),
        (55, 0x35),
        (56, 0x20),
        (57, 0x03),
        (57, 0x33),
    ]
    .map(|(offset, value)| (offset, value, ProtoError::InvalidModifiers));
    assert_server_refusals(&frame, &modifiers);
    let all_slots = patched(&patched(&frame, 26, 0xFF), 27, 0);
    assert_eq!(
        decode_server_frame(&all_slots),
        Err(ProtoError::InvalidBoard)
    );
    Ok(())
}

#[test]
fn messages_without_a_payload_refuse_one() {
    for message in [ClientMessage::QueueLeave, ClientMessage::RoomLeave] {
        let bytes = [b'D', b'Q', b'M', b'P', 2, message.kind(), 1, 0, 0];
        assert_eq!(
            decode_client_frame(&bytes),
            Err(ProtoError::TrailingBytes { remaining: 1 })
        );
    }
}
