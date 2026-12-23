use playdqmj1_sim::{
    ActionKind, AiMind, BattleState, Effect, FighterSpec, SimError, score_skill,
    supports_ai_condition,
};

use crate::fixture::tables::Tables;
use crate::fixture::{Fault, Scene, attack, cast, fighter, order};
use crate::script::{Script, WATCHED_CLASS, WATCHED_SKILL, duel, rated, score};

const VETO: i16 = i16::MIN;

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
    let mind = |tactic| AiMind { tactic };
    let mut state = duel().turn(&[cast(0, WATCHED_SKILL, 4)]).play()?.state;
    assert_eq!(score(&mut state, &script, mind(1))?, Ok(rated(None, 0)));
    assert_eq!(score(&mut state, &script, mind(0))?, Ok(rated(Some(5), 0)));
    let mut state = duel().turn(&[attack(0, 4)]).play()?.state;
    assert_eq!(score(&mut state, &script, mind(1))?, Ok(rated(Some(5), 0)));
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
fn an_ally_short_of_mana_for_its_heavy_spells_is_watched() -> Result<(), Fault> {
    for (skill, expected) in [(81, true), (82, false)] {
        let short = FighterSpec {
            max_mp: 20,
            ..fighter(&[skill])
        };
        let teams = [vec![fighter(&[WATCHED_SKILL]), short], vec![fighter(&[])]];
        let state = Scene::new("short", (1, 2), teams).start()?;
        assert_eq!(holds(&state, 66)?, expected, "skill {skill}");
    }
    Ok(())
}

#[test]
fn unsupported_conditions_stay_reported() {
    let supported = (0..320).filter(|&id| supports_ai_condition(id)).count();
    assert_eq!(supported, 235);
    for id in [252, 253, 267] {
        assert!(!supports_ai_condition(id), "condition {id}");
    }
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
fn a_careless_mind_misses_one_unpaid_skill_in_ten() -> Result<(), Fault> {
    let mut missed = 0;
    for seed in 0..500u32 {
        let poor = |wisdom| {
            let spec = FighterSpec {
                wisdom,
                max_mp: 0,
                ..fighter(&[WATCHED_SKILL])
            };
            let seed = (seed, seed.wrapping_mul(0x9E37_79B1));
            Scene::new("careless", seed, [vec![spec], vec![fighter(&[])]]).start()
        };
        let careless = poor(20)?;
        let slips = careless.generator().next_u32() % 100 < 10;
        assert_eq!(holds(&careless, 9)?, !slips, "{seed}");
        assert!(holds(&poor(21)?, 9)?, "{seed}");
        missed += usize::from(slips);
    }
    assert!((25..75).contains(&missed), "{missed}");
    Ok(())
}

#[test]
fn a_threat_is_the_weakest_or_the_strongest_blow() -> Result<(), Fault> {
    let own = FighterSpec {
        max_hp: 200,
        wisdom: 300,
        ..fighter(&[WATCHED_SKILL])
    };
    let foe = |attack| FighterSpec {
        attack,
        ..fighter(&[])
    };
    for (attacks, weakest, strongest) in [
        ([10, 300], false, true),
        ([300, 10], false, true),
        ([300, 300], true, true),
        ([10, 10], false, false),
    ] {
        let state = facing(own, attacks.map(foe).to_vec())?;
        let seen = (holds(&state, 239)?, holds(&state, 240)?);
        assert_eq!(seen, (weakest, strongest), "{attacks:?}");
    }
    Ok(())
}

#[test]
fn a_lowered_wisdom_leaves_the_known_rules_unchanged() -> Result<(), Fault> {
    let sage = FighterSpec {
        wisdom: 400,
        ..fighter(&[WATCHED_SKILL])
    };
    let scene = Scene::new(
        "dulled",
        (3, 0x2121_2121),
        [vec![sage], vec![fighter(&[58])]],
    )
    .turn(&[cast(4, 58, 0)]);
    let state = scene.play()?.state;
    let view = state.monster_view(0).ok_or("missing fighter")?;
    assert_eq!(view.wisdom, 100);
    let mut script = Script::new(&[(0, 1, 0)]);
    script.intel[..5].copy_from_slice(&[0, 0, 1, 0, 0]);
    let seen = score(&mut state.clone(), &script, AiMind::default())??;
    assert_eq!(seen.score, Some(1));
    Ok(())
}

fn sure_damage(skill: u8, stance: Option<u8>) -> Result<u16, Fault> {
    let tables = Tables::synthetic();
    let rules = tables.rules()?;
    let mut script = Script::new(&[(304, 0, 0)]);
    script.action[usize::from(skill)] = WATCHED_CLASS.to_le_bytes()[0];
    let ai = script.tables()?;
    let mut fatal = 0;
    for max_hp in 1..=200 {
        let foe = FighterSpec {
            max_hp,
            ..fighter(stance.as_slice())
        };
        let mut scene = Scene::new(
            "sure",
            (5, 0x2222_2222),
            [vec![fighter(&[skill])], vec![foe]],
        );
        if let Some(stance) = stance {
            scene = scene.turn(&[cast(4, stance, 4)]);
        }
        let mut state = scene.play()?.state;
        let rated = score_skill(&mut state, 0, AiMind::default(), skill, &ai, &rules)?;
        if rated.score != Some(0) {
            assert_eq!(fatal + 1, max_hp);
            fatal = max_hp;
        }
    }
    Ok(fatal)
}

#[test]
fn an_estimate_counts_a_barrier_and_a_full_tension() -> Result<(), Fault> {
    let breath = sure_damage(72, None)?;
    assert!(breath > 8);
    assert_eq!(sure_damage(72, Some(71))?, breath >> 2);
    assert_eq!(sure_damage(72, Some(222))?, breath);
    let blow = sure_damage(84, None)?;
    assert!(blow > 20);
    assert_eq!(sure_damage(84, Some(222))?, blow * 70 / 100);
    assert_eq!(sure_damage(84, Some(71))?, blow);
    Ok(())
}
