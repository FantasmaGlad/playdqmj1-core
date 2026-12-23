use playdqmj1_sim::{
    BattleLog, BattlePrng, FighterSpec, LogEvent, PrngState, SCOUT_MAX_BP, ScoutOdds, ScoutTarget,
    SimError, apply_scout_curve, eval_scout_contribution_bp, resolve_scout_attempt,
    roll_scout_success,
};

use crate::fixture::tables::Tables;
use crate::fixture::{Fault, Scene, attack, fighter};

const ODDS: ScoutOdds = ScoutOdds {
    rate: 100,
    owned_count: 0,
    initial_hp: 6,
    hp: 6,
    max_hp: 8,
    target_attack: 8,
    scout_attack: 16,
};
const PREY: ScoutTarget = ScoutTarget {
    slot: 4,
    rate: 100,
    owned_count: 0,
};

#[test]
fn the_curve_flattens_the_highest_chances() {
    let curved = [1_500, 2_500, 3_883, 4_500, 6_000].map(apply_scout_curve);
    assert_eq!(curved, [1_500, 2_400, 3_329, 3_600, 4_000]);
}

#[test]
fn a_contribution_weighs_damage_wounds_and_ownership() {
    let share = |odds: ScoutOdds| eval_scout_contribution_bp(7, &odds);
    assert_eq!(share(ODDS), 3_595);
    assert_eq!(
        share(ScoutOdds {
            owned_count: 1,
            ..ODDS
        }),
        1_797
    );
    assert_eq!(share(ScoutOdds { rate: 0, ..ODDS }), 0);
    assert_eq!(
        share(ScoutOdds {
            rate: u8::MAX,
            ..ODDS
        }),
        SCOUT_MAX_BP
    );
    assert_eq!(
        share(ScoutOdds {
            target_attack: 40,
            ..ODDS
        }),
        0
    );
}

#[test]
fn a_target_half_as_strong_again_is_still_wooed() {
    let share = |target_attack| {
        let odds = ScoutOdds {
            target_attack,
            scout_attack: 100,
            ..ODDS
        };
        eval_scout_contribution_bp(7, &odds)
    };
    assert_eq!(share(150), share(100));
    assert_ne!(share(150), 0);
    assert_eq!(share(151), 0);
}

#[test]
fn a_contribution_stays_exact_at_the_highest_damage() {
    let odds = |owned_count| ScoutOdds {
        rate: 254,
        owned_count,
        initial_hp: 1,
        hp: 1,
        max_hp: 9_999,
        target_attack: 1,
        scout_attack: 9_999,
    };
    assert_eq!(eval_scout_contribution_bp(9_999, &odds(0)), SCOUT_MAX_BP);
    assert_eq!(eval_scout_contribution_bp(i16::MAX, &odds(0)), SCOUT_MAX_BP);
    assert_eq!(eval_scout_contribution_bp(9_999, &odds(u16::MAX)), 343);
}

#[test]
fn the_roll_rounds_only_near_certainty() {
    let mut prng = BattlePrng::new(
        PrngState::new(0x4383, 0xDAD2_ADC5),
        PrngState::new(7, 0x1234_5678),
    );
    let rolled = roll_scout_success(3_595, &mut prng, false);
    assert_eq!((rolled.rounded_bp, rolled.roll), (3_595, 2_745));
    assert!(rolled.succeeded);
    let high = roll_scout_success(9_901, &mut prng, true);
    assert_eq!(high.rounded_bp, SCOUT_MAX_BP);
    assert!(high.succeeded);
}

fn hunt() -> Scene {
    let prey = FighterSpec {
        max_hp: 300,
        ..fighter(&[])
    };
    Scene::new("hunt", (5, 6), [vec![fighter(&[]); 2], vec![prey]])
        .in_solo()
        .turn(&[attack(0, 4)])
}

#[test]
fn an_attempt_draws_for_each_scout_then_rolls_once() -> Result<(), Fault> {
    let tables = Tables::synthetic();
    let rules = tables.rules()?;
    let mut state = hunt().play()?.state;
    let mut log = BattleLog::new();
    let before = state.generator().counter;
    let result = resolve_scout_attempt(&mut state, &[0, 1], PREY, &rules, &mut log)?;
    assert_eq!(state.generator().counter - before, 5);
    assert_eq!(
        log.as_slice(),
        [LogEvent::ScoutAttempted {
            target: 4,
            chance_bp: result.raw_bp,
            succeeded: result.succeeded,
        }]
    );
    let mut alone = hunt().play()?.state;
    let single = resolve_scout_attempt(&mut alone, &[0], PREY, &rules, &mut BattleLog::new())?;
    assert!(single.raw_bp > 0 && single.raw_bp < result.raw_bp);
    Ok(())
}

#[test]
fn a_faulty_party_is_refused_without_a_draw() -> Result<(), Fault> {
    let tables = Tables::synthetic();
    let rules = tables.rules()?;
    let state = hunt().start()?;
    let away = ScoutTarget { slot: 5, ..PREY };
    for (party, target, fault) in [
        (&[0, 0][..], PREY, SimError::DuplicateActor { slot: 0 }),
        (&[0, 9][..], PREY, SimError::InvalidSlot { slot: 9 }),
        (&[0, 2][..], PREY, SimError::InactiveSlot { slot: 2 }),
        (&[0, 4][..], PREY, SimError::InvalidTarget { slot: 4 }),
        (&[0][..], away, SimError::InactiveSlot { slot: 5 }),
    ] {
        let mut after = state;
        let mut log = BattleLog::new();
        log.push(LogEvent::Left { target: 6 })?;
        assert_eq!(
            resolve_scout_attempt(&mut after, party, target, &rules, &mut log),
            Err(fault)
        );
        assert_eq!(after, state);
        assert_eq!(log, BattleLog::new());
    }
    Ok(())
}
