use playdqmj1_proto::{
    Board, Events, FRAME_HEADER_LEN, Incoming, ProtoError, SPECTATOR_SIDE, ServerMessage,
    ShownEvent, TurnResolved, decode_server_frame,
};
use playdqmj1_sim::{
    ActionKind, BattleWinner, ChangeSource, Effect, LogEvent, LossCause, LostCause, MAX_LOG_EVENTS,
    MissCause, Outline, SideEffect, SideView, StatKind,
};

use crate::fixture::{LOG, TestResult, fallen_ally, resolved, server_frame};

const SLOTS: [u8; 6] = [0, 1, 2, 4, 5, 6];
const ITEM_SLOTS: [u8; 2] = [3, 7];
const VIEWERS: [u8; 3] = [0, 1, SPECTATOR_SIDE];

fn board_of(viewer: u8) -> Result<Board, ProtoError> {
    let own = (viewer < SPECTATOR_SIDE).then(|| fallen_ally(viewer * 4));
    Board::new(own.as_slice(), &[], [SideView::default(); 2])
}

fn encode_for(viewer: u8, log: &[LogEvent]) -> Result<Vec<u8>, ProtoError> {
    server_frame(&ServerMessage::TurnResolved(resolved(
        &board_of(viewer)?,
        log,
    )?))
}

fn encode(log: &[LogEvent]) -> Result<Vec<u8>, ProtoError> {
    encode_for(SPECTATOR_SIDE, log)
}

const fn owner_side(slot: u8) -> u8 {
    slot / 4
}

const fn subject(event: LogEvent) -> u8 {
    match event {
        LogEvent::Healed { target, .. } | LogEvent::MpChanged { target, .. } => target,
        LogEvent::ItemUsed { actor, .. } => actor,
        _ => SPECTATOR_SIDE * 4,
    }
}

fn seen_by(event: LogEvent, viewer: u8) -> Option<ShownEvent> {
    if owner_side(subject(event)) == viewer {
        return Some(ShownEvent::Told(event));
    }
    match event {
        LogEvent::MpChanged {
            source: ChangeSource::Cost | ChangeSource::Trait,
            ..
        } => None,
        LogEvent::MpChanged {
            target,
            delta,
            source,
        } if delta >= 0 => Some(ShownEvent::Outlined(Outline::MpRestored { target, source })),
        LogEvent::Healed { target, source, .. } => {
            Some(ShownEvent::Outlined(Outline::Healed { target, source }))
        }
        LogEvent::ItemUsed { actor, item_id, .. } => {
            Some(ShownEvent::Outlined(Outline::ItemUsed { actor, item_id }))
        }
        _ => Some(ShownEvent::Told(event)),
    }
}

fn encoded_for(viewer: u8, event: LogEvent) -> Result<Vec<u8>, ProtoError> {
    let frame = encode_for(viewer, &[event])?;
    Ok(frame[encode_for(viewer, &[])?.len()..].to_vec())
}

pub fn first_byte(viewer: u8, event: LogEvent) -> TestResult<u8> {
    Ok(*encoded_for(viewer, event)?.first().ok_or("no event")?)
}

fn encoded_event(event: LogEvent) -> Result<Vec<u8>, ProtoError> {
    encoded_for(owner_side(subject(event)), event)
}

const fn some_event_shown_as(shown: ShownEvent) -> LogEvent {
    match shown {
        ShownEvent::Told(event) => event,
        ShownEvent::Outlined(Outline::Healed { target, source }) => LogEvent::Healed {
            target,
            amount: 0x0777,
            source,
        },
        ShownEvent::Outlined(Outline::MpRestored { target, source }) => LogEvent::MpChanged {
            target,
            delta: 0x0777,
            source,
        },
        ShownEvent::Outlined(Outline::ItemUsed { actor, item_id }) => LogEvent::ItemUsed {
            actor,
            item_id,
            consumed: true,
        },
    }
}

fn decode(count: u16, bytes: &[u8]) -> TestResult<Result<Vec<ShownEvent>, ProtoError>> {
    decode_for(SPECTATOR_SIDE, count, bytes)
}

fn decode_for(
    viewer: u8,
    count: u16,
    bytes: &[u8],
) -> TestResult<Result<Vec<ShownEvent>, ProtoError>> {
    let mut frame = encode_for(viewer, &[])?;
    let count_at = frame.len() - 2;
    frame[count_at..].copy_from_slice(&count.to_le_bytes());
    frame.extend(bytes);
    let payload = u16::try_from(frame.len() - FRAME_HEADER_LEN)?;
    frame[6..8].copy_from_slice(&payload.to_le_bytes());
    match decode_server_frame(&frame) {
        Ok(Incoming::Message(ServerMessage::TurnResolved(turn))) => {
            Ok(Ok(turn.events.iter().collect()))
        }
        Ok(other) => Err(format!("unexpected {other:?}").into()),
        Err(error) => Ok(Err(error)),
    }
}

fn slot_events(slot: u8) -> Vec<LogEvent> {
    let target = slot;
    let mut events = vec![
        LogEvent::Reflected {
            from: slot,
            onto: 6,
        },
        LogEvent::Fainted { target },
        LogEvent::Revived { target },
        LogEvent::Left { target },
    ];
    for kind in [
        ActionKind::Attack,
        ActionKind::Defend,
        ActionKind::PsycheUp,
        ActionKind::Skill(0),
        ActionKind::Skill(u8::MAX),
        ActionKind::Item(0),
        ActionKind::Item(u8::MAX),
    ] {
        events.extend(SLOTS.map(|target| LogEvent::ActionStarted {
            actor: slot,
            target,
            kind,
        }));
    }
    for succeeded in [false, true] {
        events.extend([0, 10_000].map(|chance_bp| LogEvent::ScoutAttempted {
            target,
            chance_bp,
            succeeded,
        }));
    }
    events
}

fn item_events(actor: u8) -> [LogEvent; 4] {
    [(0, false), (0, true), (u8::MAX, false), (u8::MAX, true)].map(|(item_id, consumed)| {
        LogEvent::ItemUsed {
            actor,
            item_id,
            consumed,
        }
    })
}

fn change_events(target: u8) -> Vec<LogEvent> {
    let mut events = Vec::new();
    for &source in ChangeSource::ALL {
        for amount in [0, 1, u16::MAX] {
            events.extend([false, true].map(|critical| LogEvent::Damaged {
                target,
                amount,
                source,
                critical,
            }));
            events.push(LogEvent::Healed {
                target,
                amount,
                source,
            });
        }
        events.extend(
            [i16::MIN, -1, 0, i16::MAX].map(|delta| LogEvent::MpChanged {
                target,
                delta,
                source,
            }),
        );
    }
    let lost = LostCause::ALL.iter();
    events.extend(lost.map(|&cause| LogEvent::ActionLost {
        actor: target,
        cause,
    }));
    let missed = MissCause::ALL.iter();
    events.extend(missed.map(|&cause| LogEvent::Missed { target, cause }));
    events
}

fn status_events(target: u8) -> Vec<LogEvent> {
    let mut events = Vec::new();
    for &effect in Effect::ALL {
        events.extend(
            (1..=effect.max_level()).map(|level| LogEvent::EffectGained {
                target,
                effect,
                level,
            }),
        );
        events.extend(LossCause::ALL.iter().map(|&cause| LogEvent::EffectLost {
            target,
            effect,
            cause,
        }));
    }
    for &stat in StatKind::ALL {
        events.extend((-2..=2).map(|level| LogEvent::StageChanged {
            target,
            stat,
            level,
        }));
    }
    events.extend((0..=4).map(|stage| LogEvent::TensionChanged { target, stage }));
    events
}

fn global_events() -> Vec<LogEvent> {
    let winners = [
        BattleWinner::Side(0),
        BattleWinner::Side(1),
        BattleWinner::Draw,
    ];
    let mut events = winners
        .map(|winner| LogEvent::BattleEnded { winner })
        .to_vec();
    events.extend([0, u16::MAX].map(|turn| LogEvent::TurnEnded { turn }));
    for side in [0, 1] {
        for &effect in SideEffect::ALL {
            events.extend([false, true].map(|active| LogEvent::SideEffectChanged {
                side,
                effect,
                active,
            }));
        }
    }
    events
}

fn all_events() -> Vec<LogEvent> {
    let mut events = global_events();
    for slot in SLOTS {
        events.extend(slot_events(slot));
        events.extend(change_events(slot));
        events.extend(status_events(slot));
    }
    events.extend(ITEM_SLOTS.map(item_events).as_flattened());
    events
}

#[test]
fn every_event_round_trips_at_its_bounds() -> TestResult {
    for event in all_events() {
        for viewer in VIEWERS {
            let bytes = encoded_for(viewer, event)?;
            let shown = seen_by(event, viewer);
            assert!(bytes.len() <= 4);
            assert_eq!(bytes.is_empty(), shown.is_none(), "{event:?}");
            let count = u16::from(shown.is_some());
            let decoded = decode_for(viewer, count, &bytes)?;
            assert_eq!(decoded, Ok(shown.into_iter().collect()));
        }
    }
    Ok(())
}

fn accepted_forms(viewer: u8, head: u8) -> TestResult<usize> {
    let mut accepted = 0;
    for second in 0..=u8::MAX {
        for tail in [[0, 0], [1, 0x80], [0x10, 8], [0xFF, 0xFF]] {
            let bytes = [head, second, tail[0], tail[1]];
            for len in 1..=bytes.len() {
                if let Ok(events) = decode_for(viewer, 1, &bytes[..len])? {
                    let event = some_event_shown_as(events[0]);
                    assert_eq!(encoded_for(viewer, event)?, bytes[..len]);
                    accepted += 1;
                }
            }
        }
    }
    Ok(accepted)
}

#[test]
fn accepted_event_bytes_have_one_form() -> TestResult {
    let mut accepted = 0;
    for head in 0..=u8::MAX {
        for viewer in [owner_side(head & 7), SPECTATOR_SIDE] {
            accepted += accepted_forms(viewer, head)?;
        }
    }
    assert!(accepted > 2_000);
    Ok(())
}

#[test]
fn event_bytes_out_of_range_are_refused() -> TestResult {
    let head = |tag: u8, subject: u8| (tag << 3) | subject;
    let cases: [(&[u8], ProtoError); 29] = [
        (&[head(0, 3), 0], ProtoError::InvalidSlot(3)),
        (&[head(0, 0), 7], ProtoError::InvalidSlot(7)),
        (&[head(0, 0), 5 << 3], ProtoError::InvalidActionKind(5)),
        (&[head(1, 0), 10], ProtoError::InvalidEventCode(10)),
        (&[head(2, 0), 1, 0, 10], ProtoError::InvalidEventCode(10)),
        (
            &[head(2, 0), 1, 0, 0x40],
            ProtoError::InvalidEventCode(0x40),
        ),
        (&[head(3, 0), 7], ProtoError::InvalidEventCode(7)),
        (
            &[head(4, 0), 1, 0, 0x80],
            ProtoError::InvalidEventCode(0x80),
        ),
        (&[head(5, 0), 1, 0, 10], ProtoError::InvalidEventCode(10)),
        (&[head(6, 0), 8], ProtoError::InvalidSlot(8)),
        (&[head(7, 0), 0], ProtoError::InvalidEffectLevel(0)),
        (&[head(7, 0), 3 << 5], ProtoError::InvalidEffectLevel(3)),
        (
            &[head(7, 0), 0x1B | 1 << 5],
            ProtoError::InvalidEventCode(59),
        ),
        (&[head(8, 0), 27], ProtoError::InvalidEventCode(27)),
        (&[head(8, 0), 7 << 5], ProtoError::InvalidEventCode(0xE0)),
        (&[head(9, 0), 5 << 2], ProtoError::InvalidEventCode(20)),
        (&[head(10, 0), 5], ProtoError::InvalidTension(5)),
        (&[head(11, 2), 0], ProtoError::InvalidSide(2)),
        (&[head(11, 0), 3], ProtoError::InvalidEventCode(3)),
        (&[head(12, 3), 1, 2], ProtoError::InvalidBool(2)),
        (
            &[head(13, 0), 0x11, 0x27],
            ProtoError::InvalidChance(10_001),
        ),
        (&[head(17, 1), 0, 0], ProtoError::InvalidEventTag(17)),
        (&[head(18, 3)], ProtoError::InvalidSide(3)),
        (&[head(19, 3), 0], ProtoError::InvalidSlot(3)),
        (&[head(19, 0), 10], ProtoError::InvalidEventCode(10)),
        (&[head(20, 0), 0x80], ProtoError::InvalidEventCode(0x80)),
        (&[head(21, 0), 0], ProtoError::InvalidSlot(0)),
        (&[head(22, 0)], ProtoError::InvalidEventTag(22)),
        (&[head(31, 0)], ProtoError::InvalidEventTag(31)),
    ];
    for (bytes, error) in cases {
        assert_eq!(decode(1, bytes)?, Err(error), "{bytes:02x?}");
    }
    Ok(())
}

#[test]
fn only_an_item_event_names_an_item_slot() -> TestResult {
    let mut events = Vec::new();
    for slot in ITEM_SLOTS {
        events.extend(slot_events(slot));
        events.extend(change_events(slot));
        events.extend(status_events(slot));
        let onto_item_slot = LogEvent::Reflected {
            from: 0,
            onto: slot,
        };
        events.push(onto_item_slot);
    }
    events.extend(SLOTS.map(item_events).as_flattened());
    for event in events {
        let refused = encoded_event(event);
        assert!(
            matches!(refused, Err(ProtoError::InvalidSlot(_))),
            "{event:?}"
        );
    }
    for subject in 0..8 {
        let decoded = decode_for(owner_side(subject), 1, &[12 << 3 | subject, 5, 1])?;
        let expected = if ITEM_SLOTS.contains(&subject) {
            Ok(vec![ShownEvent::Told(LogEvent::ItemUsed {
                actor: subject,
                item_id: 5,
                consumed: true,
            })])
        } else {
            Err(ProtoError::InvalidSlot(subject))
        };
        assert_eq!(decoded, expected);
    }
    for tag in [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 13, 14, 15, 16, 19, 20] {
        for slot in ITEM_SLOTS {
            let decoded = decode(1, &[tag << 3 | slot, 0x20, 0, 0])?;
            assert_eq!(decoded, Err(ProtoError::InvalidSlot(slot)), "{tag}");
        }
    }
    Ok(())
}

#[test]
fn events_out_of_range_are_not_encoded() {
    let target = 0;
    let cases = [
        (LogEvent::Fainted { target: 3 }, ProtoError::InvalidSlot(3)),
        (
            LogEvent::Reflected { from: 0, onto: 9 },
            ProtoError::InvalidSlot(9),
        ),
        (
            LogEvent::ActionStarted {
                actor: 0,
                target: 0xFF,
                kind: ActionKind::Attack,
            },
            ProtoError::InvalidSlot(0xFF),
        ),
        (
            LogEvent::EffectGained {
                target,
                effect: Effect::Sleep,
                level: 2,
            },
            ProtoError::InvalidEffectLevel(2),
        ),
        (
            LogEvent::StageChanged {
                target,
                stat: StatKind::Attack,
                level: 3,
            },
            ProtoError::InvalidStageLevel(3),
        ),
        (
            LogEvent::TensionChanged { target, stage: 5 },
            ProtoError::InvalidTension(5),
        ),
        (
            LogEvent::SideEffectChanged {
                side: 2,
                effect: SideEffect::Seal,
                active: true,
            },
            ProtoError::InvalidSide(2),
        ),
        (
            LogEvent::ScoutAttempted {
                target,
                chance_bp: 10_001,
                succeeded: false,
            },
            ProtoError::InvalidChance(10_001),
        ),
        (
            LogEvent::BattleEnded {
                winner: BattleWinner::Side(2),
            },
            ProtoError::InvalidSide(2),
        ),
    ];
    for (event, error) in cases {
        assert_eq!(encode(&[event]), Err(error));
    }
}

#[test]
fn logs_hold_at_most_one_full_turn() -> TestResult {
    let count = MAX_LOG_EVENTS + 1;
    let error = ProtoError::InvalidEventCount {
        count,
        max: MAX_LOG_EVENTS,
    };
    let fainted = LogEvent::Fainted { target: 0 };
    assert_eq!(encode(&vec![fainted; count]), Err(error));
    let bytes = vec![14 << 3; count];
    assert_eq!(decode(u16::try_from(count)?, &bytes)?, Err(error));
    let full = decode(u16::try_from(MAX_LOG_EVENTS)?, &bytes[..MAX_LOG_EVENTS])?;
    assert_eq!(full, Ok(vec![ShownEvent::Told(fainted); MAX_LOG_EVENTS]));
    assert_eq!(
        decode(1, &bytes[..2])?,
        Err(ProtoError::TrailingBytes { remaining: 1 })
    );
    Ok(())
}

#[test]
fn events_borrow_the_frame_and_compare_by_content() -> TestResult {
    let frame = encode_for(0, &LOG)?;
    let Incoming::Message(ServerMessage::TurnResolved(turn)) = decode_server_frame(&frame)? else {
        return Err("expected a resolved turn".into());
    };
    assert_eq!(turn.events, Events::new(&LOG, 0)?);
    assert_ne!(turn.events, Events::new(&LOG[1..], 0)?);
    let shown: Vec<ShownEvent> = LOG
        .into_iter()
        .filter_map(|event| seen_by(event, 0))
        .collect();
    assert_eq!(turn.events.into_iter().collect::<Vec<_>>(), shown);
    assert_eq!(format!("{:?}", turn.events), format!("{shown:?}"));
    Ok(())
}

#[test]
fn a_viewer_is_told_what_the_screen_shows() -> TestResult {
    let log = all_events();
    for viewer in VIEWERS {
        for part in log.chunks(MAX_LOG_EVENTS) {
            let shown = || part.iter().filter_map(|&event| seen_by(event, viewer));
            assert!(Events::new(part, viewer)?.iter().eq(shown()));
            let frame = encode_for(viewer, part)?;
            let Incoming::Message(ServerMessage::TurnResolved(turn)) = decode_server_frame(&frame)?
            else {
                return Err("expected a resolved turn".into());
            };
            assert!(turn.events.iter().eq(shown()));
        }
    }
    let unknown = Events::new(&log, SPECTATOR_SIDE + 1);
    assert_eq!(unknown, Err(ProtoError::InvalidSide(3)));
    Ok(())
}

#[test]
fn a_turn_refuses_an_event_in_the_form_of_another_viewer() -> TestResult {
    let mut refused = 0;
    for event in all_events() {
        let hidden = ProtoError::HiddenEvent {
            slot: subject(event),
        };
        for (from, to) in VIEWERS
            .map(|from| VIEWERS.map(|to| (from, to)))
            .into_iter()
            .flatten()
        {
            let Some(shown) = seen_by(event, from) else {
                continue;
            };
            if seen_by(event, to) == Some(shown) {
                continue;
            }
            let bytes = encoded_for(from, event)?;
            assert_eq!(decode_for(to, 1, &bytes)?, Err(hidden), "{shown:?}");
            let log = [event];
            let misplaced = ServerMessage::TurnResolved(TurnResolved {
                events: Events::new(&log, from)?,
                ..resolved(&board_of(to)?, &[])?
            });
            assert_eq!(server_frame(&misplaced), Err(hidden), "{shown:?}");
            refused += 1;
        }
    }
    assert!(refused > 500, "{refused}");
    Ok(())
}

#[test]
fn a_payment_never_passes_for_a_gain() -> TestResult {
    for (slot, viewer) in SLOTS
        .map(|slot| VIEWERS.map(|viewer| (slot, viewer)))
        .into_iter()
        .flatten()
    {
        for source in [ChangeSource::Cost, ChangeSource::Trait] {
            let decoded = decode_for(viewer, 1, &[20 << 3 | slot, source.as_u8()])?;
            assert_eq!(decoded, Err(ProtoError::HiddenEvent { slot }));
        }
    }
    Ok(())
}
