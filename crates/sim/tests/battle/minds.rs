use playdqmj1_sim::{
    ActionKind, AiMind, BattleLog, BattleMode, BattleOrder, BattlePrng, FighterSpec, PrngState,
    SimError, choose_skill, resolve_turn, score_skill, validate_order,
};

use crate::fixture::catalog;
use crate::fixture::tables::Tables;
use crate::fixture::{Fault, IDLE, Scene, attack, cast, fighter};
use crate::scenes::turns;
use crate::script::{Script, WATCHED_SKILL, duel};

const VETO: i16 = i16::MIN;
const TARGET_DRAW: u32 = 1;

const fn pairs(tied: u32) -> u32 {
    tied * (tied + 1) / 2
}

#[test]
fn a_choice_keeps_the_best_score_and_draws_for_each_tie() -> Result<(), Fault> {
    let tables = Tables::synthetic();
    let rules = tables.rules()?;
    let script = Script::new(&[(0, 40, 0)]).correct(66, 2, 25);
    let mind = AiMind {
        tactic: 2,
        instinct: 0,
    };
    let mut state = duel().start()?;
    let choice = choose_skill(&mut state, 0, mind, &script.tables()?, &rules)?;
    assert_eq!(
        (choice.order, choice.score),
        (cast(0, WATCHED_SKILL, 4), Some(40))
    );
    let refused = Script::new(&[(0, VETO, 0)])
        .correct(0, 2, -1)
        .correct(32, 2, -1)
        .correct(61, 2, -1)
        .correct(66, 2, -1)
        .correct(IDLE, 2, -1);
    let mut state = duel().start()?;
    let before = state.generator().counter;
    let choice = choose_skill(&mut state, 0, mind, &refused.tables()?, &rules)?;
    assert_eq!((choice.order, choice.score), (attack(0, 4), None));
    assert_eq!(
        state.generator().counter - before,
        pairs(5) + pairs(28) + TARGET_DRAW
    );
    let mut state = duel().start()?;
    let plain = AiMind { tactic: 3, ..mind };
    let choice = choose_skill(&mut state, 0, plain, &script.tables()?, &rules)?;
    assert_eq!((choice.order, choice.score), (attack(0, 4), None));
    assert_eq!(state.generator().counter - before, TARGET_DRAW);
    Ok(())
}

#[test]
fn a_mind_that_any_foe_would_fell_defends_three_times_out_of_four() -> Result<(), Fault> {
    let tables = Tables::synthetic();
    let rules = tables.rules()?;
    let script = Script::new(&[]);
    let ai = script.tables()?;
    let plain = AiMind {
        tactic: 3,
        instinct: 0,
    };
    let start = |wisdom, value: u32| {
        let doomed = FighterSpec {
            wisdom,
            max_hp: 5,
            ..fighter(&[])
        };
        let teams = [vec![doomed], vec![fighter(&[]); 2]];
        Scene::new("doomed", (3, value.wrapping_mul(0x9E37_79B1)), teams).start()
    };
    let mut defences = 0;
    for value in 0..64 {
        let mut state = start(21, value)?;
        let drawn = state.generator().next_u32();
        let choice = choose_skill(&mut state, 0, plain, &ai, &rules)?;
        let defends = drawn & 3 != 0;
        let expected = if defends {
            ActionKind::Defend
        } else {
            ActionKind::Attack
        };
        assert_eq!((choice.order.kind, choice.score), (expected, None));
        defences += usize::from(defends);
        let choice = choose_skill(&mut start(20, value)?, 0, plain, &ai, &rules)?;
        assert_eq!(choice.order.kind, ActionKind::Attack);
    }
    assert!((1..64).contains(&defences));
    Ok(())
}

#[test]
fn a_mind_that_fells_two_foes_never_defends() -> Result<(), Fault> {
    let tables = Tables::synthetic();
    let rules = tables.rules()?;
    let script = Script::new(&[]);
    let mind = AiMind {
        tactic: 3,
        instinct: 0,
    };
    let frail = FighterSpec {
        max_hp: 5,
        ..fighter(&[])
    };
    for value in 0..32u32 {
        let teams = [vec![frail], vec![frail; 2]];
        let mut state =
            Scene::new("slayer", (3, value.wrapping_mul(0x9E37_79B1)), teams).start()?;
        let choice = choose_skill(&mut state, 0, mind, &script.tables()?, &rules)?;
        assert_eq!(choice.order.kind, ActionKind::Attack);
    }
    Ok(())
}

#[test]
fn a_chosen_order_is_always_accepted() -> Result<(), Fault> {
    let tables = Tables::synthetic();
    let rules = tables.rules()?;
    let script = Script::new(&[]);
    let ai = script.tables()?;
    let known: Vec<u8> = catalog::SKILLS.iter().map(|row| row.id).collect();
    let (mut lost, mut kinds) = (0, std::collections::BTreeSet::new());
    for seed in 0..1_500u32 {
        let start = usize::try_from(seed)? % known.len();
        let ids: Vec<u8> = known[start..]
            .iter()
            .copied()
            .take(5)
            .filter(|id| *id != 0)
            .collect();
        let poor = FighterSpec {
            max_mp: u16::try_from(seed % 6)?,
            ..fighter(&ids)
        };
        let mut state = Scene::new(
            "chosen",
            (seed, seed.wrapping_mul(0x9E37_79B1)),
            [vec![poor; 2], vec![poor; 2]],
        )
        .start()?;
        for _ in 0..4 {
            if state.winner().is_some() {
                break;
            }
            let mut orders = Vec::new();
            for slot in [0, 1, 4, 5] {
                if state.foe_view(slot).is_some_and(|view| view.alive) {
                    let mind = AiMind {
                        tactic: seed.to_le_bytes()[0] % 4,
                        instinct: 0,
                    };
                    let choice = choose_skill(&mut state, slot, mind, &ai, &rules)?;
                    assert_eq!(choice.order.actor, slot);
                    lost += usize::from(validate_order(&state, &choice.order, &rules).is_err());
                    kinds.insert(format!("{:?}", choice.order.kind));
                    orders.push(choice.order);
                }
            }
            resolve_turn(&mut state, &orders, &rules, &mut BattleLog::new())
                .map_err(|error| format!("{seed}: {error} {orders:?}"))?;
        }
    }
    assert!(lost > 0);
    assert!(kinds.len() > 90, "{}", kinds.len());
    Ok(())
}

#[test]
fn a_mind_sets_aside_the_skills_a_turn_would_refuse() -> Result<(), Fault> {
    let mut tables = Tables::synthetic();
    tables.damage[3 * 8] = 250;
    let rules = tables.rules()?;
    let script = Script::new(&[]).correct(3, 0, 100).correct(110, 0, 90);
    let script = script.correct(1, 0, 80);
    let ai = script.tables()?;
    let chosen = |skills: &[u8], solo: bool| -> Result<BattleOrder, Fault> {
        let teams = [vec![fighter(skills)], vec![fighter(&[])]];
        let scene = Scene::new("aside", (1, 2), teams);
        let mut state = if solo { scene.in_solo() } else { scene }.start()?;
        let choice = choose_skill(&mut state, 0, AiMind::default(), &ai, &rules)?;
        assert_eq!(validate_order(&state, &choice.order, &rules), Ok(()));
        Ok(choice.order)
    };
    assert_eq!(chosen(&[1, 3, 110], false)?, cast(0, 110, 4));
    assert_eq!(chosen(&[1, 3, 110], true)?, cast(0, 1, 4));
    let idle = [ActionKind::Attack, ActionKind::Skill(IDLE)];
    assert!(idle.contains(&chosen(&[3], false)?.kind));
    assert!(idle.contains(&chosen(&[110], true)?.kind));
    Ok(())
}

#[test]
fn a_mind_without_a_playable_action_changes_nothing() -> Result<(), Fault> {
    let mut tables = Tables::synthetic();
    tables.damage[0] = 105;
    let rules = tables.rules()?;
    let script = Script::new(&[]);
    let ai = script.tables()?;
    let mut state = duel().in_solo().start()?;
    let before = state;
    let plain = AiMind {
        tactic: 3,
        instinct: 0,
    };
    let choice = choose_skill(&mut state, 0, plain, &ai, &rules);
    assert_eq!(choice, Err(SimError::UnsupportedInSolo { tokugi_id: 0 }));
    assert_eq!(state, before);
    Ok(())
}

#[test]
fn a_mind_has_nothing_to_choose_in_a_finished_battle() -> Result<(), Fault> {
    let tables = Tables::synthetic();
    let rules = tables.rules()?;
    let script = Script::new(&[]);
    let ai = script.tables()?;
    let over = turns::victory_stops_the_turn().play()?.state;
    for slot in [0, 4] {
        let mut state = over;
        let choice = choose_skill(&mut state, slot, AiMind::default(), &ai, &rules);
        assert_eq!(choice, Err(SimError::BattleOver));
        let rated = score_skill(&mut state, slot, AiMind::default(), 0, &ai, &rules);
        assert_eq!(rated, Err(SimError::BattleOver));
        assert_eq!(state, over);
    }
    Ok(())
}

#[test]
fn a_mind_outside_the_tables_is_refused() -> Result<(), Fault> {
    let tables = Tables::synthetic();
    let rules = tables.rules()?;
    let script = Script::new(&[]);
    let ai = script.tables()?;
    let mut state = duel().start()?;
    let before = state;
    for mind in [
        AiMind {
            tactic: 4,
            instinct: 0,
        },
        AiMind {
            tactic: 0,
            instinct: 3,
        },
    ] {
        assert_eq!(
            choose_skill(&mut state, 0, mind, &ai, &rules),
            Err(SimError::InvalidMind { slot: 0 })
        );
    }
    assert_eq!(
        choose_skill(&mut state, 3, AiMind::default(), &ai, &rules),
        Err(SimError::InactiveSlot { slot: 3 })
    );
    let mut wild = duel().in_solo().start()?;
    assert_eq!(
        choose_skill(&mut wild, 4, AiMind::default(), &ai, &rules),
        Err(SimError::ScriptedFighter { slot: 4 })
    );
    assert_eq!(state, before);
    Ok(())
}

#[test]
fn a_seeded_turn_keeps_no_trace_of_a_consulted_mind() -> Result<(), Fault> {
    let tables = Tables::synthetic();
    let rules = tables.rules()?;
    let script = Script::new(&[]);
    let ai = script.tables()?;
    let mut scene = duel();
    scene.mode = BattleMode::WifiSynced;
    let start = scene.start()?;
    let play = |consulted: bool| -> Result<_, Fault> {
        let (mut state, mut summaries) = (start, Vec::new());
        for turn in 0..3u32 {
            if consulted {
                let before = state.generator();
                choose_skill(&mut state, 0, AiMind::default(), &ai, &rules)?;
                assert_ne!(state.generator(), before);
            }
            let seeded = PrngState::new(turn, 0x5151_5151);
            state.set_prng(BattlePrng::new(state.prng().solo, seeded));
            let orders = [cast(0, 1, 4), attack(1, 4), attack(4, 0)];
            summaries.push(resolve_turn(
                &mut state,
                &orders,
                &rules,
                &mut BattleLog::new(),
            )?);
        }
        Ok((state, summaries))
    };
    assert_eq!(play(false)?, play(true)?);
    Ok(())
}

#[test]
fn a_mind_with_a_prepared_skill_names_the_first_standing_foe() -> Result<(), Fault> {
    let tables = Tables::synthetic();
    let rules = tables.rules()?;
    let script = Script::new(&[]);
    let ai = script.tables()?;
    for prepared in [182, 183] {
        let scene = Scene::new(
            "prepared",
            (7, 0x2323_2323),
            [vec![fighter(&[prepared])], vec![fighter(&[]); 3]],
        )
        .turn(&[cast(0, prepared, 0)]);
        let mut state = scene.play()?.state;
        let before = state;
        let choice = choose_skill(&mut state, 0, AiMind::default(), &ai, &rules)?;
        assert_eq!((choice.order, choice.score), (attack(0, 4), None));
        assert_eq!(state, before);
    }
    Ok(())
}
