mod fixture;

use fixture::{Tables, unit};
use playdqmj1_sim::{
    ActionKind, BattleMode, BattlePrng, BattleState, BattleWinner, Combatant, CombatantFlags,
    EventBuffer, PrngState, SIDE_SLOTS, SimError, SlotAction, resolve_ordered_turn,
};

fn prng() -> BattlePrng {
    BattlePrng::new(PrngState::new(1, 2), PrngState::new(3, 4))
}

#[test]
fn from_teams_places_each_side_in_its_slots() -> Result<(), SimError> {
    let mut benched = unit(7, 30, 10, 10, 10);
    benched.flags = CombatantFlags::default();
    let first = [unit(9, 10, 10, 10, 10), benched];
    let second = [unit(9, 20, 10, 10, 10); SIDE_SLOTS];
    let state = BattleState::from_teams(BattleMode::Arena, prng(), [&first, &second])?;

    assert_eq!(state.mode, BattleMode::Arena);
    assert_eq!(state.turn, 0);
    assert_eq!((state.player_side_bit, state.enemy_side_bit), (0, 4));
    assert_eq!(state.prng, prng());
    let placed = state.combatants.map(|c| (c.is_active(), c.side, c.hp));
    assert_eq!(
        placed,
        [
            (true, 0, 10),
            (true, 0, 30),
            (false, 0, 0),
            (false, 0, 0),
            (true, 1, 20),
            (true, 1, 20),
            (true, 1, 20),
            (true, 1, 20),
        ]
    );
    Ok(())
}

#[test]
fn from_teams_rejects_empty_and_oversized_teams() {
    let member = unit(0, 10, 10, 10, 10);
    let oversized = [member; SIDE_SLOTS + 1];
    let build = |first: &[Combatant], second: &[Combatant]| {
        BattleState::from_teams(BattleMode::Solo, prng(), [first, second])
    };
    assert_eq!(
        build(&[], &[member]),
        Err(SimError::InvalidTeamSize {
            side: 0,
            count: 0,
            max: SIDE_SLOTS,
        })
    );
    assert_eq!(
        build(&[member], &oversized),
        Err(SimError::InvalidTeamSize {
            side: 1,
            count: SIDE_SLOTS + 1,
            max: SIDE_SLOTS,
        })
    );
}

#[test]
fn winner_follows_the_sides_left_standing() -> Result<(), SimError> {
    let team = [unit(0, 10, 10, 10, 10); 2];
    let mut state = BattleState::from_teams(BattleMode::Solo, prng(), [&team, &team])?;
    assert_eq!(state.winner(), None);
    state.combatants[4].hp = 0;
    assert_eq!(state.winner(), None);
    state.combatants[5].hp = 0;
    assert_eq!(state.winner(), Some(BattleWinner::Side(0)));
    state.combatants[0].hp = 0;
    state.combatants[1].hp = 0;
    assert_eq!(state.winner(), Some(BattleWinner::Draw));
    state.combatants[5].hp = 1;
    assert_eq!(state.winner(), Some(BattleWinner::Side(1)));
    Ok(())
}

#[test]
fn a_lethal_turn_yields_the_attacking_side() -> Result<(), String> {
    let tables = Tables::synthetic();
    let rules = tables.rules()?;
    let strong = [unit(0, 100, 400, 20, 30)];
    let weak = [unit(1, 5, 10, 10, 10)];
    let mut state = BattleState::from_teams(BattleMode::Arena, prng(), [&strong, &weak])
        .map_err(|e| format!("{e}"))?;
    let attack = SlotAction {
        actor: 0,
        target: 4,
        kind: ActionKind::Attack,
        critical: false,
    };
    resolve_ordered_turn(&mut state, &[attack], &rules, &mut EventBuffer::new())
        .map_err(|e| format!("{e}"))?;
    assert_eq!(state.winner(), Some(BattleWinner::Side(0)));
    Ok(())
}
