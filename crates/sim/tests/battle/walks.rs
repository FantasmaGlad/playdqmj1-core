use playdqmj1_sim::{ActionKind, BattleLog, FighterSpec, LogEvent, MissCause, resolve_turn};

use crate::fixture::catalog::Flag;
use crate::fixture::events::{missed, started};
use crate::fixture::tables::Tables;
use crate::fixture::{Fault, Scene, attack, cast, defend, fighter};

const RELEASED: u8 = 244;
const FOREIGN: u8 = 3;

fn set_flags(tables: &mut Tables, skill: u8, flags: u32) {
    let record = usize::from(skill) * 40;
    tables.tokugi[record + 28..record + 32].copy_from_slice(&flags.to_le_bytes());
}

fn last_turn(scene: &Scene, tables: &Tables) -> Result<Vec<LogEvent>, Fault> {
    let rules = tables.rules()?;
    let mut state = scene.start()?;
    let mut log = BattleLog::new();
    for orders in &scene.turns {
        resolve_turn(&mut state, orders, &rules, &mut log)?;
    }
    Ok(log.as_slice().to_vec())
}

#[test]
fn a_revival_that_is_not_granted_ends_the_walk() -> Result<(), Fault> {
    let mut tables = Tables::synthetic();
    set_flags(&mut tables, RELEASED, Flag::SHROUDED);
    for seed in 0..500 {
        let scene = Scene::new(
            "shrouded_release",
            (seed, seed.wrapping_mul(0x9E37_79B1)),
            [
                vec![fighter(&[69]), fighter(&[182]), fighter(&[])],
                vec![fighter(&[])],
            ],
        )
        .turn(&[defend(0), cast(1, 182, 1), defend(2), defend(4)])
        .turn(&[cast(0, 69, 0), attack(1, 4), defend(2), defend(4)]);
        let log = last_turn(&scene, &tables)?;
        let begun = started(1, 0, ActionKind::Skill(RELEASED));
        let at = log.iter().position(|event| *event == begun);
        let walk = &log[at.ok_or("no release")?..];
        let expected = [missed(0, MissCause::Shrouded), missed(1, MissCause::Failed)];
        assert_eq!(walk[1..3], expected, "{seed}");
        assert!(!walk.contains(&missed(2, MissCause::Failed)), "{seed}");
    }
    Ok(())
}

#[test]
fn a_walk_ends_for_every_formula_and_flag() -> Result<(), Fault> {
    let nimble = |skills: &[u8]| FighterSpec {
        max_hp: 900,
        agility: 900,
        ..fighter(skills)
    };
    let mut tables = Tables::synthetic();
    set_flags(&mut tables, FOREIGN, u32::MAX);
    let record = usize::from(FOREIGN) * 40;
    tables.tokugi[record + 5..record + 7].copy_from_slice(&[3, 1]);
    tables.damage[usize::from(FOREIGN) * 8 + 4] = 1;
    for formula in (0..=u8::MAX).filter(|formula| !matches!(formula, 191..=205 | 208..)) {
        tables.damage[usize::from(FOREIGN) * 8] = formula;
        for seed in 0..20 {
            let scene = Scene::new(
                "foreign_walk",
                (seed, seed.wrapping_mul(0x9E37_79B1)),
                [
                    vec![fighter(&[FOREIGN]), fighter(&[]), fighter(&[])],
                    vec![nimble(&[60, 69]), nimble(&[]), nimble(&[69])],
                ],
            )
            .turn(&[
                cast(4, 60, 0),
                defend(0),
                defend(1),
                defend(2),
                defend(5),
                defend(6),
            ])
            .turn(&[
                cast(0, FOREIGN, 4),
                defend(1),
                defend(2),
                cast(4, 69, 4),
                defend(5),
                cast(6, 69, 6),
            ]);
            let log = last_turn(&scene, &tables).map_err(|error| format!("{formula}: {error}"))?;
            assert!(log.len() < 100, "{formula}: {}", log.len());
        }
    }
    Ok(())
}
