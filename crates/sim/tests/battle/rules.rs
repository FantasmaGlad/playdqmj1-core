use playdqmj1_sim::{
    ActionKind, BattleWinner, ChangeSource, Effect, LogEvent, LossCause, LostCause, MissCause,
    SideEffect, StatKind,
};

use crate::fixture::Fault;
use crate::fixture::events::{actors, ended, events, gained, hit, lost, missed, started};
use crate::scenes::{ailments, blows, turns};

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
    assert_eq!(
        replaced,
        [
            ActionKind::Skill(235),
            ActionKind::Skill(233),
            ActionKind::Skill(233),
            ActionKind::Skill(233),
            ActionKind::Skill(233),
        ]
    );
    Ok(())
}

#[test]
fn poison_strikes_after_each_bearers_own_action() -> Result<(), Fault> {
    let turn = events(&ailments::poison(), 3)?;
    let guard = |actor| started(actor, actor, ActionKind::Defend);
    assert_eq!(
        turn[..8],
        [
            guard(6),
            gained(6, Effect::Guard, 1),
            hit(6, 50, ChangeSource::Envenom),
            guard(5),
            gained(5, Effect::Guard, 1),
            guard(4),
            gained(4, Effect::Guard, 1),
            hit(4, 50, ChangeSource::Envenom),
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
    assert_eq!(
        turn[1],
        LogEvent::Damaged {
            target: 5,
            amount: 194,
            source: ChangeSource::Action,
            critical: true,
        }
    );
    Ok(())
}

#[test]
fn a_fallen_target_is_replaced_by_a_standing_one() -> Result<(), Fault> {
    let turn = events(&blows::fallen_target(), 0)?;
    let targets: Vec<u8> = turn
        .iter()
        .filter_map(|event| match event {
            LogEvent::ActionStarted { target, .. } => Some(*target),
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
    assert_eq!(actors(&turn), [4, 5, 6, 2, 1, 0]);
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
                LogEvent::ActionStarted { actor, kind, .. } if actor / 4 == side => Some(*kind),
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
