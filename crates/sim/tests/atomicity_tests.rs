mod fixture;

use fixture::{Tables, unit};
use playdqmj1_sim::{
    ActionKind, BattleEvent, BattleMode, BattlePrng, BattleState, EventBuffer, MAX_TURN_EVENTS,
    PrngState, SimError, SlotAction, StatusFlags, apply_status, resolve_action,
    resolve_battle_item, resolve_ordered_turn, resolve_scout_attempt, tick_end_of_turn,
};

fn battle() -> BattleState {
    let mut state = BattleState {
        mode: BattleMode::WifiSynced,
        enemy_side_bit: 4,
        prng: BattlePrng::new(PrngState::default(), PrngState::new(11, 0xBEEF_1234)),
        ..BattleState::default()
    };
    state.combatants[0] = unit(0, 100, 60, 20, 200);
    state.combatants[0].hp = 40;
    state.combatants[4] = unit(1, 100, 30, 20, 1);
    apply_status(&mut state.combatants[0], StatusFlags::POISON, 3);
    state
}

fn order(actor: u8, target: u8, kind: ActionKind) -> SlotAction {
    SlotAction {
        actor,
        target,
        kind,
        critical: false,
    }
}

fn recorded(count: usize) -> Result<EventBuffer, SimError> {
    let mut events = EventBuffer::new();
    for _ in 0..count {
        events.push(BattleEvent::default())?;
    }
    Ok(events)
}

#[test]
fn a_failed_turn_leaves_state_and_events_untouched() -> Result<(), String> {
    let tables = Tables::synthetic();
    let rules = tables.rules()?;
    let before = battle();
    let events_before = recorded(3).map_err(|e| format!("{e}"))?;
    let (mut state, mut events) = (before, events_before);
    let plan = [
        order(0, 4, ActionKind::Skill(1)),
        order(4, 0, ActionKind::Skill(2)),
    ];
    assert_eq!(
        resolve_ordered_turn(&mut state, &plan, &rules, &mut events),
        Err(SimError::UnsupportedFormula {
            tokugi_id: 2,
            formula: 99,
        })
    );
    assert_eq!(state, before);
    assert_eq!(state.state_digest(), before.state_digest());
    assert_eq!(events, events_before);
    Ok(())
}

#[test]
fn a_full_event_buffer_changes_nothing() -> Result<(), String> {
    let tables = Tables::synthetic();
    let rules = tables.rules()?;
    let before = battle();
    let events_before = recorded(MAX_TURN_EVENTS).map_err(|e| format!("{e}"))?;
    let full = SimError::EventBufferFull {
        capacity: MAX_TURN_EVENTS,
    };

    let (mut state, mut events) = (before, events_before);
    let attack = order(0, 4, ActionKind::Attack);
    assert_eq!(
        resolve_action(&mut state, attack, &rules, &mut events),
        Err(full)
    );
    assert_eq!((state, events), (before, events_before));
    assert_eq!(
        resolve_battle_item(&mut state, 0, 0, 0, &rules, &mut events),
        Err(full)
    );
    assert_eq!((state, events), (before, events_before));
    assert_eq!(tick_end_of_turn(&mut state, &mut events), Err(full));
    assert_eq!((state, events), (before, events_before));
    assert_eq!(
        resolve_scout_attempt(&mut state, &[0], 4, 0, &rules, &mut events),
        Err(full)
    );
    assert_eq!((state, events), (before, events_before));
    Ok(())
}

#[test]
fn a_scout_attempt_with_a_bad_party_slot_draws_nothing() -> Result<(), String> {
    let tables = Tables::synthetic();
    let rules = tables.rules()?;
    let before = battle();
    let (mut state, mut events) = (before, EventBuffer::new());
    assert_eq!(
        resolve_scout_attempt(&mut state, &[0, 9], 4, 0, &rules, &mut events),
        Err(SimError::InvalidSlot { slot: 9 })
    );
    assert_eq!(state, before);
    Ok(())
}
