use playdqmj1_sim::{
    ActionKind, BattleLog, BattleWinner, ChangeSource, Effect, LogEvent, LossCause, LostCause,
    MissCause, PrngState, SideEffect, StatKind, resolve_turn,
};

use crate::fixture::events::{actors, ended, events, gained, hit, lost, missed, started};
use crate::fixture::tables::Tables;
use crate::fixture::{Fault, IDLE, Scene, attack, cast, defend, fighter, idlers};
use crate::scenes::{ailments, arms, blows, turns};

#[test]
fn only_a_physical_blow_wakes_a_sleeper() -> Result<(), Fault> {
    let struck = ailments::sleep_and_blows().play()?;
    let causes = |scene: &crate::fixture::Report| {
        scene
            .turns
            .iter()
            .flat_map(|(_, log)| log.as_slice().iter().copied())
            .filter(|event| {
                matches!(
                    event,
                    LogEvent::EffectLost {
                        effect: Effect::Sleep,
                        ..
                    }
                )
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(causes(&struck), [ended(4, Effect::Sleep, LossCause::Hit)]);
    let singed = ailments::sleep_and_spells().play()?;
    assert_eq!(
        causes(&singed),
        [ended(4, Effect::Sleep, LossCause::Expired)]
    );
    Ok(())
}

#[test]
fn a_counter_of_n_costs_n_plus_one_actions() -> Result<(), Fault> {
    let report = ailments::paralysis().play()?;
    let lost_by_the_first = report
        .turns
        .iter()
        .flat_map(|(_, log)| log.as_slice())
        .filter(|event| **event == lost(4, LostCause::Paralysis))
        .count();
    assert_eq!(lost_by_the_first, 2);
    let stunned = events(&ailments::stun(), 1)?;
    assert_eq!(
        stunned[..2],
        [
            lost(4, LostCause::Stun),
            ended(4, Effect::Stun, LossCause::Expired)
        ]
    );
    let pinned = events(&ailments::pinned(), 1)?;
    assert!(pinned.contains(&lost(4, LostCause::Pinned)));
    Ok(())
}

#[test]
fn confusion_replaces_the_order_and_costs_no_mana() -> Result<(), Fault> {
    let report = ailments::confusion().play()?;
    let replaced: Vec<ActionKind> = report
        .turns
        .iter()
        .flat_map(|(_, log)| log.as_slice())
        .filter_map(|event| match event {
            LogEvent::ActionStarted {
                actor: 4 | 5, kind, ..
            } => Some(*kind),
            _ => None,
        })
        .filter(|kind| *kind != ActionKind::Skill(67))
        .collect();
    let expected = [235, 235, 233, 234, 235, 233, 233].map(ActionKind::Skill);
    assert_eq!(replaced, expected);
    Ok(())
}

#[test]
fn poison_strikes_after_each_bearers_own_action() -> Result<(), Fault> {
    let turn = events(&ailments::poison(), 3)?;
    let guard = |actor| started(actor, actor, ActionKind::Defend);
    assert_eq!(
        turn[..8],
        [
            guard(4),
            gained(4, Effect::Guard, 1),
            hit(4, 50, ChangeSource::Envenom),
            guard(5),
            gained(5, Effect::Guard, 1),
            guard(6),
            gained(6, Effect::Guard, 1),
            hit(6, 50, ChangeSource::Envenom),
        ]
    );
    Ok(())
}

#[test]
fn seals_and_shortage_lose_the_action() -> Result<(), Fault> {
    let seals = ailments::seals();
    assert!(events(&seals, 1)?.contains(&lost(4, LostCause::SpellSeal)));
    assert!(events(&seals, 2)?.contains(&lost(4, LostCause::DanceSeal)));
    assert!(events(&seals, 3)?.contains(&lost(4, LostCause::BreathSeal)));
    let drained = events(&turns::lost_action(), 0)?;
    assert!(drained.contains(&lost(0, LostCause::NotEnoughMp)));
    assert!(actors(&drained).contains(&1));
    let barred = events(&turns::side_seal(), 0)?;
    assert!(barred.contains(&lost(1, LostCause::SideSeal)));
    assert!(!barred.contains(&lost(4, LostCause::SideSeal)));
    assert!(barred.contains(&LogEvent::SideEffectChanged {
        side: 0,
        effect: SideEffect::Seal,
        active: false,
    }));
    Ok(())
}

#[test]
fn blind_and_dodged_blows_are_told_apart() -> Result<(), Fault> {
    let blind = events(&ailments::blindness(), 1)?;
    assert!(blind.contains(&missed(4, MissCause::Blindness)));
    let dodged = events(&blows::dodges(), 0)?;
    assert!(dodged.contains(&missed(4, MissCause::Evaded)));
    let immune = events(&ailments::resisted_ailments(), 1)?;
    assert!(immune.contains(&missed(5, MissCause::Immune)));
    assert!(immune.contains(&missed(6, MissCause::Immune)));
    Ok(())
}

#[test]
fn a_critical_blow_is_flagged() -> Result<(), Fault> {
    let turn = events(&blows::criticals(), 4)?;
    assert!(turn.contains(&LogEvent::Damaged {
        target: 5,
        amount: 204,
        source: ChangeSource::Action,
        critical: true,
    }));
    Ok(())
}

#[test]
fn a_fallen_target_is_replaced_by_a_standing_one() -> Result<(), Fault> {
    let turn = events(&blows::fallen_target(), 0)?;
    let targets: Vec<u8> = turn
        .iter()
        .filter_map(|event| match event {
            LogEvent::ActionStarted {
                actor: 0..3,
                target,
                ..
            } => Some(*target),
            _ => None,
        })
        .collect();
    assert_eq!(targets[0], 4);
    assert!(
        targets[1..]
            .iter()
            .all(|&target| target == 5 || target == 6)
    );
    Ok(())
}

#[test]
fn stages_expire_on_their_own_counter() -> Result<(), Fault> {
    let report = ailments::rising_stages().play()?;
    let last = report
        .turns
        .iter()
        .flat_map(|(_, log)| log.as_slice())
        .filter(|event| {
            matches!(
                event,
                LogEvent::StageChanged {
                    stat: StatKind::Attack,
                    ..
                }
            )
        })
        .copied()
        .collect::<Vec<_>>();
    let changed = |level| LogEvent::StageChanged {
        target: 0,
        stat: StatKind::Attack,
        level,
    };
    assert_eq!(last, [changed(2), changed(0)]);
    Ok(())
}

#[test]
fn initiative_follows_priorities_then_paces() -> Result<(), Fault> {
    let turn = events(&turns::priorities(), 0)?;
    assert_eq!(actors(&turn), [4, 5, 6, 1, 2, 0]);
    let paced = events(&turns::paces(), 0)?;
    assert_eq!(actors(&paced), [4, 1, 0]);
    Ok(())
}

#[test]
fn a_repeated_side_skill_becomes_an_attack_for_wild_fighters() -> Result<(), Fault> {
    let turn = events(&turns::repeated_skill(), 0)?;
    let kinds = |side: u8| {
        turn.iter()
            .filter_map(|event| match event {
                LogEvent::ActionStarted { actor, kind, .. }
                    if actor / 4 == side && *kind != ActionKind::Skill(IDLE) =>
                {
                    Some(*kind)
                }
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(kinds(0), [ActionKind::Skill(9); 2]);
    assert_eq!(kinds(1), [ActionKind::Skill(9), ActionKind::Attack]);
    Ok(())
}

#[test]
fn explicit_orders_never_act_twice() -> Result<(), Fault> {
    let turn = events(&turns::double_action(), 0)?;
    assert_eq!(actors(&turn), [0]);
    Ok(())
}

#[test]
fn the_turn_stops_at_victory() -> Result<(), Fault> {
    let report = turns::victory_stops_the_turn().play()?;
    let (summary, log) = &report.turns[0];
    assert_eq!(actors(log.as_slice()).len(), 1);
    assert_eq!(report.state.winner(), Some(BattleWinner::Side(0)));
    assert_eq!(
        log.as_slice()[log.as_slice().len() - 2..],
        [
            LogEvent::TurnEnded { turn: summary.turn },
            LogEvent::BattleEnded {
                winner: BattleWinner::Side(0),
            },
        ]
    );
    Ok(())
}

#[test]
fn initiative_is_drawn_in_slot_order() -> Result<(), Fault> {
    let members = [0u8, 1, 2, 4, 5, 6];
    for seed in 0..200u32 {
        let value = seed.wrapping_mul(0x9E37_79B1);
        let scene = Scene::new(
            "draws",
            (seed, value),
            [vec![fighter(&[]); 3], vec![fighter(&[]); 3]],
        )
        .turn(&members.map(|slot| attack(slot, 4 - slot / 4 * 4)));
        let mut prng = PrngState::new(seed, value);
        let mut scores = members.map(|slot| (100 * (prng.next_u32() % 51 + 50) / 100, slot));
        scores.sort_by_key(|&(score, _)| std::cmp::Reverse(score));
        if scores.windows(2).any(|pair| pair[0].0 == pair[1].0) {
            continue;
        }
        let expected = scores.map(|(_, slot)| slot);
        let turn = events(&scene, 0)?;
        assert_eq!(actors(&turn), expected, "{seed}");
    }
    Ok(())
}

#[test]
fn a_guarding_fighter_does_not_riposte() -> Result<(), Fault> {
    let riposted = |turn| -> Result<bool, Fault> {
        Ok(events(&arms::guarded_riposte(), turn)?.iter().any(|event| {
            matches!(
                event,
                LogEvent::Damaged {
                    source: ChangeSource::Riposte,
                    ..
                }
            )
        }))
    };
    assert_eq!([riposted(0)?, riposted(1)?], [false, true]);
    Ok(())
}

#[test]
fn a_heal_prefers_the_ally_that_can_revive() -> Result<(), Fault> {
    let turn = events(&arms::favoured_reviver(), 1)?;
    assert!(turn.contains(&started(0, 2, ActionKind::Skill(32))));
    Ok(())
}

#[test]
fn wild_fighters_share_no_skill_reserved_to_one_of_them() -> Result<(), Fault> {
    let reserved: Vec<u8> = [
        5..=12,
        14..=16,
        29..=31,
        34..=36,
        38..=38,
        41..=41,
        43..=43,
        45..=45,
        47..=47,
        49..=49,
        51..=51,
        53..=53,
        55..=55,
        57..=57,
        59..=60,
        62..=62,
        65..=65,
        68..=68,
        72..=81,
        83..=83,
        85..=85,
        87..=87,
        89..=89,
        91..=91,
        93..=93,
        95..=95,
        97..=97,
        101..=103,
        105..=106,
        124..=125,
        127..=128,
        130..=131,
        133..=134,
        136..=137,
        139..=140,
        142..=143,
        145..=146,
        151..=157,
        160..=161,
        163..=164,
        166..=170,
        175..=176,
        178..=178,
        182..=183,
        190..=190,
    ]
    .into_iter()
    .flatten()
    .collect();
    let mut tables = Tables::synthetic();
    for skill in 1..=u8::MAX {
        if [218, 220, 233, 234, 235, 244, 245].contains(&skill) {
            continue;
        }
        let (row, model) = (usize::from(skill), 9);
        tables.damage.copy_within(model * 8..model * 8 + 8, row * 8);
        tables
            .tokugi
            .copy_within(model * 40..model * 40 + 40, row * 40);
        let rules = tables.rules()?;
        let wild = vec![fighter(&[skill]); 2];
        let scene = Scene::new("wild", (3, 0x5D5D_5D5D), [vec![fighter(&[])], wild]).in_solo();
        let mut state = scene.start()?;
        let mut log = BattleLog::new();
        let orders = [defend(0), cast(4, skill, 0), cast(5, skill, 0)];
        resolve_turn(&mut state, &orders, &rules, &mut log)?;
        let swung = log.as_slice().iter().any(|event| {
            matches!(
                event,
                LogEvent::ActionStarted {
                    kind: ActionKind::Attack,
                    ..
                }
            )
        });
        assert_eq!(swung, reserved.contains(&skill), "{skill}");
    }
    Ok(())
}

#[test]
fn the_turn_counter_wraps() -> Result<(), Fault> {
    let tables = Tables::synthetic();
    let rules = tables.rules()?;
    let still = Scene::new("still", (1, 1), [vec![fighter(&[])], vec![fighter(&[])]]);
    let mut state = still.start()?;
    let orders = idlers(&state, &[]);
    let mut log = BattleLog::new();
    for _ in 0..u16::MAX {
        resolve_turn(&mut state, &orders, &rules, &mut log)?;
    }
    assert_eq!(state.turn(), u16::MAX);
    resolve_turn(&mut state, &orders, &rules, &mut log)?;
    assert_eq!(state.turn(), 0);
    Ok(())
}

#[test]
fn a_player_who_falls_with_a_solo_foe_is_beaten() -> Result<(), Fault> {
    let state = turns::mutual_fall_in_solo().play()?.state;
    assert_eq!(state.winner(), Some(BattleWinner::Side(1)));
    Ok(())
}

#[test]
fn two_sides_that_fall_together_draw() -> Result<(), Fault> {
    let report = turns::mutual_fall().play()?;
    assert_eq!(report.state.winner(), Some(BattleWinner::Draw));
    let turn = events(&turns::mutual_fall(), 0)?;
    assert_eq!(
        turn[turn.len() - 4..],
        [
            LogEvent::Fainted { target: 4 },
            LogEvent::Fainted { target: 0 },
            LogEvent::TurnEnded { turn: 0 },
            LogEvent::BattleEnded {
                winner: BattleWinner::Draw,
            },
        ]
    );
    Ok(())
}

#[test]
fn a_full_tension_is_not_told_again() -> Result<(), Fault> {
    let tensed = LogEvent::TensionChanged {
        target: 0,
        stage: 4,
    };
    let scene = Scene::new(
        "tensed",
        (83, 0x1F1F_1F1F),
        [vec![fighter(&[222])], vec![fighter(&[])]],
    )
    .turn(&[cast(0, 222, 0)])
    .turn(&[cast(0, 222, 0)]);
    let told = |turn| -> Result<bool, Fault> { Ok(events(&scene, turn)?.contains(&tensed)) };
    assert_eq!([told(0)?, told(1)?], [true, false]);
    Ok(())
}
