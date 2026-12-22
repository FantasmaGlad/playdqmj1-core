use playdqmj1_sim::{
    ActionKind, BattleLog, BattleState, FighterSpec, MAX_LOG_EVENTS, SimError, TeamSpec, Traits,
    item_slot, resolve_turn,
};

use crate::fixture::catalog::Flag;
use crate::fixture::tables::Tables;
use crate::fixture::{Fault, Scene, attack, cast, defend, fighter, give, order};
use crate::scenes;

const BUSIEST_TURN: usize = 81;

fn crowded() -> Scene {
    let hardened = FighterSpec {
        max_hp: 999,
        weapon: 125,
        traits: Traits::from_bits(
            Traits::RIPOSTE
                | Traits::HP_RECOVERY
                | Traits::MP_RECOVERY
                | Traits::POISON_ATTACK
                | Traits::PARALYSIS_ATTACK,
        )
        .unwrap_or_default(),
        ..fighter(&[44, 45, 48, 52, 66, 71, 82, 155, 156, 165, 172, 188])
    };
    let mut scene = Scene::new(
        "crowded",
        (500, 0x5A5A_1234),
        [vec![hardened; 3], vec![hardened; 3]],
    )
    .stock(0, 18, 9)
    .stock(1, 18, 9);
    for skills in [[45, 82, 71], [48, 165, 188], [52, 66, 156], [155, 45, 82]] {
        let orders: Vec<_> = [0u8, 1, 2, 4, 5, 6]
            .into_iter()
            .map(|slot| {
                let skill = skills[usize::from(slot % 4)];
                let foe = 4 - slot / 4 * 4;
                cast(
                    slot,
                    skill,
                    if skill > 150 && skill < 160 {
                        foe
                    } else {
                        slot
                    },
                )
            })
            .collect();
        scene = scene.turn(&orders);
    }
    scene.turn(&[
        give(3, 18, 0),
        give(7, 18, 4),
        cast(0, 172, 4),
        cast(4, 172, 0),
        attack(1, 4),
        attack(2, 4),
        attack(5, 0),
        attack(6, 0),
    ])
}

#[test]
fn the_busiest_turns_stay_far_below_the_log_capacity() -> Result<(), Fault> {
    let mut longest = 0;
    for scene in scenes::all().into_iter().chain([crowded()]) {
        for (_, log) in scene.play()?.turns {
            longest = longest.max(log.as_slice().len());
        }
    }
    assert_eq!(longest, BUSIEST_TURN);
    assert!(longest * 4 < MAX_LOG_EVENTS);
    Ok(())
}

#[test]
fn a_battle_starts_at_full_health_and_never_beyond() -> Result<(), Fault> {
    let state = crowded().start()?;
    for slot in [0, 1, 2, 4, 5, 6] {
        let view = state.monster_view(slot).ok_or("missing fighter")?;
        assert_eq!((view.hp, view.mp), (view.max_hp, view.max_mp));
    }
    assert_eq!((item_slot(0), item_slot(1)), (3, 7));
    assert!(state.monster_view(3).is_none());
    assert!(state.monster_view(8).is_none());
    Ok(())
}

#[test]
fn a_foreign_table_cannot_push_tension_past_its_limit() -> Result<(), Fault> {
    let mut tables = Tables::synthetic();
    let flags = Flag::PHYSICAL | Flag::CRITICAL;
    tables.tokugi[220 * 40 + 28..220 * 40 + 32].copy_from_slice(&flags.to_le_bytes());
    let rules = tables.rules()?;
    let lucky = FighterSpec {
        attack: 999,
        weapon: 114,
        ..fighter(&[])
    };
    let mut reached = Vec::new();
    for seed in 0..200 {
        let scene = Scene::new(
            "foreign",
            (seed, 0x0D0D_0D0D),
            [vec![lucky], vec![fighter(&[])]],
        );
        let mut state = scene.start()?;
        let orders = [order(0, 0, ActionKind::PsycheUp), defend(4)];
        resolve_turn(&mut state, &orders, &rules, &mut BattleLog::new())?;
        reached.push(state.monster_view(0).ok_or("missing fighter")?.tension);
    }
    reached.sort_unstable();
    reached.dedup();
    assert_eq!(reached, [1, 4]);
    Ok(())
}

#[test]
fn out_of_range_fighters_are_refused() -> Result<(), Fault> {
    let scene = crowded();
    let refused = [
        FighterSpec {
            level: 0,
            ..fighter(&[])
        },
        FighterSpec {
            level: 100,
            ..fighter(&[])
        },
        FighterSpec {
            max_hp: 0,
            ..fighter(&[])
        },
        FighterSpec {
            max_hp: 10_000,
            ..fighter(&[])
        },
        FighterSpec {
            max_mp: 10_000,
            ..fighter(&[])
        },
        FighterSpec {
            attack: 1_000,
            ..fighter(&[])
        },
        FighterSpec {
            defense: 1_000,
            ..fighter(&[])
        },
        FighterSpec {
            agility: 1_000,
            ..fighter(&[])
        },
        FighterSpec {
            wisdom: 1_000,
            ..fighter(&[])
        },
        FighterSpec {
            resistances: [8; 28],
            ..fighter(&[])
        },
    ];
    let prng = *scene.start()?.prng();
    let start = |fighters: &[FighterSpec]| {
        let team = |fighters| TeamSpec {
            fighters,
            items: playdqmj1_sim::Inventory::default(),
        };
        BattleState::start(scene.mode, prng, [team(&scene.teams[0]), team(fighters)])
    };
    for spec in refused {
        assert_eq!(
            start(&[fighter(&[]), spec]),
            Err(SimError::InvalidFighter { side: 1, member: 1 })
        );
    }
    for count in [0, 4] {
        assert_eq!(
            start(&vec![fighter(&[]); count]),
            Err(SimError::InvalidTeamSize {
                side: 1,
                count,
                max: 3,
            })
        );
    }
    Ok(())
}
