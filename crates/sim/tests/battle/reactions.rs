use playdqmj1_sim::{
    ChangeSource, Effect, FighterSpec, LogEvent, LossCause, MissCause, Outline, Secret, SideEffect,
    Traits,
};

use crate::fixture::events::{actors, ended, events, hit, missed};
use crate::fixture::{Fault, Scene, cast, defend, fighter, give};
use crate::scenes::{blows, items, protections, recovery};

#[test]
fn a_reflected_blow_strikes_its_sender() -> Result<(), Fault> {
    let onto = |from, onto| LogEvent::Reflected { from, onto };
    for (scene, turn, sender) in [
        (protections::counter(), 0, 0),
        (protections::mirror(), 1, 0),
        (protections::headwind(), 1, 1),
        (protections::interception(), 0, 0),
        (protections::reflecting_tier(), 0, 0),
        (protections::reflected_group(), 0, 0),
    ] {
        let turn = events(&scene, turn)?;
        assert!(turn.contains(&onto(4, sender)), "{}", scene.name);
        let returned = turn.iter().any(|event| {
            matches!(
                event,
                LogEvent::Damaged { target, source: ChangeSource::Reflection, .. }
                    if *target == sender
            )
        });
        assert!(returned, "{}", scene.name);
    }
    let sheltered = events(&protections::reflecting_tier(), 0)?;
    assert!(sheltered.contains(&onto(4, 1)));
    assert!(
        !sheltered
            .iter()
            .any(|event| matches!(event, LogEvent::Damaged { target: 1, .. }))
    );
    Ok(())
}

#[test]
fn an_absorbing_tier_turns_damage_into_health() -> Result<(), Fault> {
    let turn = events(&protections::absorbing_tier(), 1)?;
    assert!(turn.iter().any(|event| matches!(
        event,
        LogEvent::Healed {
            target: 4,
            source: ChangeSource::Absorption,
            ..
        }
    )));
    Ok(())
}

#[test]
fn single_use_protections_are_consumed() -> Result<(), Fault> {
    let warded = events(&protections::ward(), 1)?;
    assert!(warded.contains(&missed(4, MissCause::Warded)));
    assert!(warded.contains(&ended(4, Effect::ActionWard, LossCause::Consumed)));
    let shrouded = events(&protections::shroud(), 1)?;
    assert!(shrouded.contains(&missed(4, MissCause::Shrouded)));
    assert!(shrouded.contains(&ended(4, Effect::Shroud, LossCause::TurnEnd)));
    let blown = events(&protections::headwind(), 1)?;
    assert!(blown.contains(&LogEvent::SideEffectChanged {
        side: 1,
        effect: SideEffect::Headwind,
        active: false,
    }));
    Ok(())
}

#[test]
fn a_revived_fighter_waits_for_the_next_turn() -> Result<(), Fault> {
    let turn = events(&recovery::revived_in_the_turn(), 0)?;
    assert_eq!(actors(&turn), [4, 0]);
    assert!(turn.contains(&LogEvent::Revived { target: 1 }));
    Ok(())
}

#[test]
fn items_report_their_use_and_leave_the_stock() -> Result<(), Fault> {
    let used = |item_id, consumed| LogEvent::ItemUsed {
        actor: 3,
        item_id,
        consumed,
    };
    let scene = items::kept_or_spent();
    assert!(events(&scene, 0)?.contains(&used(0, false)));
    let report = scene.play()?;
    let spent = (1..5)
        .map(|turn| events(&scene, turn))
        .collect::<Result<Vec<_>, _>>()?
        .iter()
        .filter(|turn| turn.contains(&used(8, true)))
        .count();
    assert_eq!(spent, 2);
    let stock = report.state.inventory(0).ok_or("no inventory")?;
    assert_eq!((stock.count(0), stock.count(8)), (1, 1));
    for item_id in [1, 6, 8, 11, 12, 15, 17] {
        let turn = events(&items::on_the_fallen(item_id), 2)?;
        assert_eq!(turn[0], missed(1, MissCause::NoEffect), "item {item_id}");
    }
    Ok(())
}

#[test]
fn an_item_leaves_no_effect_on_the_fallen() -> Result<(), Fault> {
    for item_id in [14, 16, 18] {
        let report = items::on_the_fallen(item_id).play()?;
        let (_, log) = report.turns.last().ok_or("no turn")?;
        let marked = log.as_slice().iter().any(|event| {
            matches!(
                event,
                LogEvent::EffectGained { target: 1, .. } | LogEvent::StageChanged { target: 1, .. }
            )
        });
        assert!(!marked, "item {item_id}");
        let stock = report.state.inventory(0).ok_or("no inventory")?;
        assert_eq!(stock.count(item_id), 0, "item {item_id}");
    }
    Ok(())
}

#[test]
fn a_draining_weapon_feeds_on_its_own_blow() -> Result<(), Fault> {
    for turn in [1, 2] {
        let turn = events(&blows::drain_before_a_riposte(), turn)?;
        let amount = |wanted: u8, blow: ChangeSource| {
            turn.iter().find_map(|event| match event {
                LogEvent::Damaged {
                    target,
                    amount,
                    source,
                    ..
                } if *target == wanted && *source == blow => Some(*amount),
                _ => None,
            })
        };
        let struck = amount(4, ChangeSource::Action).ok_or("no blow")?;
        let answered = amount(0, ChangeSource::Riposte).ok_or("no riposte")?;
        assert_ne!(struck / 2, answered / 2);
        assert!(turn.contains(&LogEvent::Healed {
            target: 0,
            amount: struck / 2,
            source: ChangeSource::Trait,
        }));
    }
    Ok(())
}

#[test]
fn a_fallen_interceptor_shields_nobody() -> Result<(), Fault> {
    let turn = events(&protections::interception_until_the_fall(), 0)?;
    let at = |wanted: LogEvent| turn.iter().position(|event| *event == wanted);
    let fallen = at(LogEvent::Fainted { target: 4 }).ok_or("no fall")?;
    let lowered = LogEvent::SideEffectChanged {
        side: 1,
        effect: SideEffect::Interceptor,
        active: false,
    };
    assert_eq!(at(lowered), Some(fallen + 1));
    let struck = |events: &[LogEvent], wanted: u8| {
        events
            .iter()
            .any(|event| matches!(event, LogEvent::Damaged { target, .. } if *target == wanted))
    };
    assert!(!struck(&turn[..fallen], 5) && !struck(&turn[..fallen], 6));
    assert!(struck(&turn[fallen..], 5) && struck(&turn[fallen..], 6));
    Ok(())
}

#[test]
fn a_riposte_answers_with_a_plain_attack() -> Result<(), Fault> {
    let turn = events(&blows::riposte(), 0)?;
    assert!(turn.iter().any(|event| matches!(
        event,
        LogEvent::Damaged {
            target: 0,
            source: ChangeSource::Riposte,
            ..
        }
    )));
    let recoil = events(&blows::scaled_blows(), 2)?;
    assert!(recoil.contains(&hit(0, 76, ChangeSource::Recoil)));
    Ok(())
}

#[test]
fn a_mana_change_names_its_cause() -> Result<(), Fault> {
    let thirsty = FighterSpec {
        traits: Traits::from_bits(Traits::MP_RECOVERY).ok_or("trait")?,
        agility: 900,
        ..fighter(&[63, 81])
    };
    let scene = Scene::new(
        "causes",
        (90, 0x2D2D_2D2D),
        [
            vec![thirsty],
            vec![FighterSpec {
                max_hp: 999,
                ..fighter(&[1])
            }],
        ],
    )
    .stock(1, 6, 1)
    .turn(&[cast(0, 81, 4), defend(4)])
    .turn(&[cast(0, 63, 4), cast(4, 1, 0)])
    .turn(&[defend(0), defend(4), give(7, 6, 4)]);
    let causes = |turn| -> Result<Vec<_>, Fault> {
        let turn = events(&scene, turn)?;
        let changes = turn.iter().filter_map(|event| match event {
            LogEvent::MpChanged { target, source, .. } => {
                Some((*target, *source, event.secret_of()))
            }
            _ => None,
        });
        Ok(changes.collect())
    };
    let event = |owner| Some(Secret::Event { owner });
    let restored = |target, source| {
        let outline = Outline::MpRestored { target, source };
        let owner = target;
        Some(Secret::Detail { owner, outline })
    };
    let expected = [
        (0, ChangeSource::Cost, event(0)),
        (4, ChangeSource::Action, None),
        (
            0,
            ChangeSource::Absorption,
            restored(0, ChangeSource::Absorption),
        ),
        (0, ChangeSource::Trait, event(0)),
        (4, ChangeSource::Cost, event(4)),
    ];
    assert_eq!(causes(1)?, expected);
    assert_eq!(
        causes(2)?[0],
        (4, ChangeSource::Action, restored(4, ChangeSource::Action))
    );
    Ok(())
}

#[test]
fn a_wild_side_uses_an_item_without_spending_it() -> Result<(), Fault> {
    let scene = items::wild_supplies();
    for turn in [0, 1] {
        assert!(events(&scene, turn)?.contains(&LogEvent::ItemUsed {
            actor: 7,
            item_id: 1,
            consumed: false,
        }));
    }
    let state = scene.play()?.state;
    assert_eq!(state.inventory(1).map(|stock| stock.count(1)), Some(1));
    Ok(())
}
