use playdqmj1_formats::tables::ai::AiTables;
use playdqmj1_sim::{
    ActionKind, AiMind, AiScore, BattleLog, BattleMode, BattleOrder, BattlePrng, BattleState,
    Effect, FighterSpec, PrngState, SimError, choose_skill, resolve_turn, score_skill,
    supports_ai_condition, validate_order,
};

use crate::fixture::catalog;
use crate::fixture::tables::Tables;
use crate::fixture::{Fault, IDLE, Scene, attack, cast, fighter, order};
use crate::scenes::turns;

const VETO: i16 = i16::MIN;
const DEFAULT_CLASS: usize = 0;
const WATCHED_CLASS: usize = 1;
const WATCHED_SKILL: u8 = 1;
const TARGET_DRAW: u32 = 1;

const fn pairs(tied: u32) -> u32 {
    tied * (tied + 1) / 2
}

struct Script {
    action: [u8; 256],
    correct: [u8; 2_048],
    intel: [u8; 2_560],
    pattern: [u8; 480],
}

impl Script {
    fn new(rules: &[(u16, i16, i16)]) -> Self {
        let mut script = Self {
            action: [0; 256],
            correct: [0; 2_048],
            intel: [1; 2_560],
            pattern: [0xFF; 480],
        };
        script.action[usize::from(WATCHED_SKILL)] = WATCHED_CLASS.to_le_bytes()[0];
        for (record, rule) in script.pattern[240..]
            .as_chunks_mut::<6>()
            .0
            .iter_mut()
            .zip(rules)
        {
            record[..2].copy_from_slice(&rule.0.to_le_bytes());
            record[2..4].copy_from_slice(&rule.1.to_le_bytes());
            record[4..].copy_from_slice(&rule.2.to_le_bytes());
        }
        assert_eq!(script.action[0], DEFAULT_CLASS.to_le_bytes()[0]);
        script
    }

    fn correct(mut self, skill_id: u8, tactic: u8, value: i16) -> Self {
        let offset = (usize::from(skill_id) * 4 + usize::from(tactic)) * 2;
        self.correct[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
        self
    }

    fn tables(&self) -> Result<AiTables<'_>, Fault> {
        Ok(AiTables::parse(
            &self.action,
            &self.correct,
            &self.intel,
            &self.pattern,
            &[0; 1_280],
            &[0; 768],
            &[0; 32],
        )?)
    }
}

fn duel() -> Scene {
    let wary = FighterSpec {
        wisdom: 300,
        ..fighter(&[1, 32, 61, 66])
    };
    Scene::new("minds", (11, 0x3C3C_3C3C), [vec![wary; 2], vec![wary]])
}

fn score(
    state: &mut BattleState,
    script: &Script,
    mind: AiMind,
) -> Result<Result<AiScore, SimError>, Fault> {
    let tables = Tables::synthetic();
    let rules = tables.rules()?;
    Ok(score_skill(
        state,
        0,
        mind,
        WATCHED_SKILL,
        &script.tables()?,
        &rules,
    ))
}

const fn rated(score: Option<i16>, missing_conditions: u16) -> AiScore {
    AiScore {
        score,
        missing_conditions,
    }
}

#[test]
fn a_score_adds_the_correction_and_every_known_rule() -> Result<(), Fault> {
    let mut state = duel().start()?;
    let script = Script::new(&[(0, 40, -40), (21, 7, -7), (3, 500, 500), (56, 9, 1)]).correct(
        WATCHED_SKILL,
        0,
        100,
    );
    let seen = score(&mut state, &script, AiMind::default())?;
    assert_eq!(seen, Ok(rated(Some(134), 1)));
    let vetoed = Script::new(&[(0, VETO, 0), (0, 50, 0)]);
    let seen = score(&mut state, &vetoed, AiMind::default())?;
    assert_eq!(seen, Ok(rated(None, 0)));
    Ok(())
}

#[test]
fn a_rule_beyond_the_fighters_wit_is_skipped() -> Result<(), Fault> {
    let mut script = Script::new(&[(8, 40, 0), (0, 2, 0)]);
    script.intel[8 * 5 + 1] = 0;
    let seen = score(&mut duel().start()?, &script, AiMind::default())?;
    assert_eq!(seen, Ok(rated(Some(2), 0)));
    Ok(())
}

#[test]
fn a_varied_tactic_never_repeats_the_last_skill() -> Result<(), Fault> {
    let script = Script::new(&[(0, 5, 0)]);
    let mind = |tactic| AiMind {
        tactic,
        instinct: 0,
    };
    let mut state = duel().turn(&[cast(0, WATCHED_SKILL, 4)]).play()?.state;
    assert_eq!(score(&mut state, &script, mind(1))?, Ok(rated(None, 0)));
    assert_eq!(score(&mut state, &script, mind(0))?, Ok(rated(Some(5), 0)));
    let mut state = duel().turn(&[attack(0, 4)]).play()?.state;
    assert_eq!(score(&mut state, &script, mind(1))?, Ok(rated(Some(5), 0)));
    Ok(())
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

fn holds(state: &BattleState, condition_id: u16) -> Result<bool, Fault> {
    let script = Script::new(&[(condition_id, 1, 0)]);
    let seen = score(&mut state.clone(), &script, AiMind::default())??;
    assert_eq!(seen.missing_conditions, 0, "{condition_id}");
    Ok(seen.score == Some(1))
}

#[test]
fn conditions_follow_the_battlefield() -> Result<(), Fault> {
    let start = duel().start()?;
    let slept = duel().turn(&[cast(0, 61, 4)]).play()?.state;
    let mirrored = duel().turn(&[cast(4, 66, 4)]).play()?.state;
    let tense = duel()
        .turn(&[order(0, 0, ActionKind::PsycheUp)])
        .play()?
        .state;
    for (condition, state, expected) in [
        (0, &start, true),
        (5, &start, false),
        (5, &slept, false),
        (8, &start, true),
        (9, &start, false),
        (21, &tense, true),
        (21, &start, false),
        (56, &start, false),
        (132, &slept, true),
        (133, &slept, true),
        (119, &mirrored, true),
        (120, &mirrored, true),
        (61, &mirrored, true),
        (162, &start, false),
        (177, &start, false),
        (234, &start, true),
    ] {
        assert_eq!(holds(state, condition)?, expected, "condition {condition}");
    }
    Ok(())
}

#[test]
fn unsupported_conditions_stay_reported() {
    let supported = (0..320).filter(|&id| supports_ai_condition(id)).count();
    assert_eq!(supported, 58);
    assert!(!supports_ai_condition(276));
}

#[test]
fn wisdom_selects_the_column_of_known_rules() -> Result<(), Fault> {
    for (wisdom, level) in [
        (0, 0),
        (20, 0),
        (21, 1),
        (300, 1),
        (301, 2),
        (690, 2),
        (691, 3),
        (850, 3),
        (851, 4),
        (999, 4),
    ] {
        let sage = FighterSpec {
            wisdom,
            ..fighter(&[WATCHED_SKILL])
        };
        let scene = Scene::new("wisdom", (1, 2), [vec![sage], vec![fighter(&[])]]);
        for column in 0..5 {
            let mut script = Script::new(&[(0, 1, 0)]);
            script.intel[..5].fill(0);
            script.intel[column] = 1;
            let seen = score(&mut scene.start()?, &script, AiMind::default())??;
            let expected = i16::from(column == level);
            assert_eq!(seen.score, Some(expected), "{wisdom} {column}");
        }
    }
    Ok(())
}

fn facing(own: FighterSpec, foes: Vec<FighterSpec>) -> Result<BattleState, SimError> {
    Scene::new("facing", (1, 2), [vec![own], foes]).start()
}

#[test]
fn conditions_hold_from_their_exact_bound() -> Result<(), Fault> {
    let sage = FighterSpec {
        wisdom: 300,
        ..fighter(&[WATCHED_SKILL])
    };
    let quick = |agility| {
        vec![FighterSpec {
            agility,
            ..fighter(&[])
        }]
    };
    for (gap, outpaced) in [(49, false), (50, true), (89, true)] {
        let state = facing(sage, quick(100 + gap))?;
        assert_eq!(holds(&state, 250)?, outpaced, "{gap}");
    }
    let tiers = |tiers: &[u8]| {
        tiers
            .iter()
            .map(|&tier| FighterSpec {
                resistances: [tier; 28],
                ..fighter(&[])
            })
            .collect::<Vec<_>>()
    };
    for (resisted, firm, firmer) in [
        (&[2, 2][..], false, false),
        (&[3], true, false),
        (&[4], true, false),
        (&[4, 5], true, false),
        (&[5], true, true),
        (&[4, 5, 6], true, true),
    ] {
        let state = facing(sage, tiers(resisted))?;
        let seen = (holds(&state, 175)?, holds(&state, 176)?);
        assert_eq!(seen, (firm, firmer), "{resisted:?}");
    }
    Ok(())
}

#[test]
fn a_bargain_weighs_the_cost_of_a_skill_that_fells() -> Result<(), Fault> {
    let sage = FighterSpec {
        wisdom: 300,
        ..fighter(&[WATCHED_SKILL])
    };
    let foe = |max_hp| {
        vec![FighterSpec {
            max_hp,
            ..fighter(&[])
        }]
    };
    for (cost, expected) in [(0i16, 100), (1, 98), (3, 60), (10, 35), (24, 4), (26, 0)] {
        let mut tables = Tables::synthetic();
        let record = usize::from(WATCHED_SKILL) * 40;
        tables.tokugi[record + 2..record + 4].copy_from_slice(&cost.to_le_bytes());
        let rules = tables.rules()?;
        let script = Script::new(&[(304, 7, 7)]);
        let rate = |max_hp| -> Result<Option<i16>, Fault> {
            let mut state = facing(sage, foe(max_hp))?;
            let (mind, ai) = (AiMind::default(), script.tables()?);
            Ok(score_skill(&mut state, 0, mind, WATCHED_SKILL, &ai, &rules)?.score)
        };
        assert_eq!(rate(1)?, Some(expected), "{cost}");
        assert_eq!(rate(999)?, Some(0), "{cost}");
    }
    Ok(())
}

#[test]
fn a_poisoned_ally_is_watched_two_doses_from_its_fall() -> Result<(), Fault> {
    let (mut close, mut safe) = ([0, 0], 0);
    for (skill, share) in [(155, 16), (156, 6)] {
        for max_hp in (20..400).step_by(7) {
            let weak = FighterSpec {
                max_hp,
                agility: 0,
                wisdom: 300,
                ..fighter(&[WATCHED_SKILL])
            };
            let scene = Scene::new(
                "poisoned",
                (u32::from(max_hp), 0x5E5E_5E5E),
                [vec![weak], vec![fighter(&[skill]); 2]],
            )
            .turn(&[cast(4, skill, 0)])
            .turn(&[attack(4, 0)]);
            for count in 1..=2 {
                let state = scene.up_to(count).play()?.state;
                let view = state.monster_view(0).ok_or("missing fighter")?;
                if state.winner().is_some() || view.effects.level(Effect::Poison) == 0 {
                    continue;
                }
                let expected = view.hp <= (view.max_hp / share).max(1) * 2;
                assert_eq!(
                    holds(&state, 278)?,
                    expected,
                    "{skill} {max_hp} {}",
                    view.hp
                );
                if expected {
                    close[usize::from(skill == 156)] += 1;
                } else {
                    safe += 1;
                }
            }
        }
    }
    assert!(
        close.iter().all(|&count| count > 0) && safe > 0,
        "{close:?}"
    );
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
