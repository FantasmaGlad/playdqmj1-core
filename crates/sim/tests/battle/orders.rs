use playdqmj1_formats::tables::growth::DamageTable;
use playdqmj1_formats::tables::skill::TokugiTable;
use playdqmj1_sim::{
    ActionKind, AiMind, BattleLog, BattleOrder, BattleRules, BattleState, FighterSpec, FoeScript,
    LogEvent, LostCause, SimError, Traits, TurnMinds, resolve_turn, resolve_turn_with_minds,
    validate_order, validate_orders,
};

use crate::fixture::tables::Tables;
use crate::fixture::{Fault, Scene, attack, cast, defend, fighter, give, idlers, order};
use crate::scenes::{self, ailments, items, turns};

fn started() -> Result<BattleState, SimError> {
    Scene::new(
        "orders",
        (1, 2),
        [
            vec![fighter(&[1, 32, 37, 110, 220])],
            vec![fighter(&[1]), fighter(&[1])],
        ],
    )
    .stock(0, 1, 1)
    .start()
}

fn verdict(state: &BattleState, order: BattleOrder) -> Result<Result<(), SimError>, Fault> {
    let tables = Tables::synthetic();
    Ok(validate_order(state, &order, &tables.rules()?))
}

#[test]
fn malformed_orders_name_their_fault() -> Result<(), Fault> {
    let state = started()?;
    let unknown = |slot, tokugi_id| SimError::UnknownSkill { slot, tokugi_id };
    for (order, fault) in [
        (attack(9, 4), SimError::InvalidSlot { slot: 9 }),
        (attack(1, 4), SimError::InactiveSlot { slot: 1 }),
        (attack(3, 4), SimError::InactiveSlot { slot: 3 }),
        (attack(0, 6), SimError::InactiveSlot { slot: 6 }),
        (attack(0, 200), SimError::InvalidSlot { slot: 200 }),
        (attack(0, 0), SimError::InvalidTarget { slot: 0 }),
        (cast(0, 1, 0), SimError::InvalidTarget { slot: 0 }),
        (cast(0, 32, 4), SimError::InvalidTarget { slot: 4 }),
        (cast(0, 9, 4), unknown(0, 9)),
        (cast(4, 32, 4), unknown(4, 32)),
        (
            cast(0, 3, 4),
            SimError::UnsupportedFormula {
                tokugi_id: 3,
                formula: 250,
            },
        ),
        (give(0, 1, 0), SimError::NotAnItemSlot { slot: 0 }),
        (give(9, 1, 0), SimError::InvalidSlot { slot: 9 }),
        (give(3, 6, 0), SimError::ItemUnavailable { item_id: 6 }),
        (give(7, 1, 4), SimError::ItemUnavailable { item_id: 1 }),
        (give(3, 1, 4), SimError::InvalidTarget { slot: 4 }),
        (give(3, 1, 1), SimError::InactiveSlot { slot: 1 }),
        (give(3, 40, 0), SimError::InvalidItem { item_id: 40 }),
        (
            give(3, 5, 0),
            SimError::UnsupportedItem {
                item_id: 5,
                formula: 250,
            },
        ),
    ] {
        assert_eq!(verdict(&state, order)?, Err(fault), "{order:?}");
    }
    for order in [
        attack(0, 5),
        cast(0, 1, 4),
        cast(0, 32, 0),
        defend(4),
        give(3, 1, 0),
    ] {
        assert_eq!(verdict(&state, order)?, Ok(()), "{order:?}");
    }
    Ok(())
}

#[test]
fn mana_is_checked_at_order_time() -> Result<(), Fault> {
    let drained = turns::lost_action().play()?.state;
    assert_eq!(
        verdict(&drained, cast(0, 1, 4))?,
        Err(SimError::InsufficientMp {
            slot: 0,
            required: 3,
            available: 0,
        })
    );
    let tables = Tables::synthetic();
    let rules = tables.rules()?;
    let orders = [cast(0, 1, 4), attack(1, 4)];
    let refused = SimError::InsufficientMp {
        slot: 0,
        required: 3,
        available: 0,
    };
    assert_eq!(validate_orders(&drained, 0, &orders, &rules), Err(refused));
    assert_eq!(
        validate_orders(&drained, 0, &[attack(0, 4), attack(1, 4)], &rules),
        Ok(())
    );
    let mut next = drained;
    let mut log = BattleLog::new();
    let mut orders = vec![cast(0, 1, 4)];
    orders.extend(idlers(&next, &orders));
    resolve_turn(&mut next, &orders, &rules, &mut log)?;
    assert!(log.as_slice().contains(&LogEvent::ActionLost {
        actor: 0,
        cause: LostCause::NotEnoughMp,
    }));
    Ok(())
}

#[test]
fn theft_is_refused_in_solo_battles_only() -> Result<(), Fault> {
    let teams = || [vec![fighter(&[110])], vec![fighter(&[])]];
    let arena = Scene::new("theft", (1, 1), teams()).start()?;
    assert_eq!(verdict(&arena, cast(0, 110, 4))?, Ok(()));
    let solo = Scene::new("theft", (1, 1), teams()).in_solo().start()?;
    assert_eq!(
        verdict(&solo, cast(0, 110, 4))?,
        Err(SimError::UnsupportedInSolo { tokugi_id: 110 })
    );
    Ok(())
}

fn refuse(state: &BattleState, orders: &[BattleOrder], fault: SimError) -> Result<(), Fault> {
    let tables = Tables::synthetic();
    let mut after = *state;
    let mut log = BattleLog::new();
    log.push(LogEvent::Left { target: 6 })?;
    let outcome = resolve_turn(&mut after, orders, &tables.rules()?, &mut log);
    assert_eq!(outcome, Err(fault));
    assert_eq!(after, *state);
    assert_eq!(log, BattleLog::new());
    Ok(())
}

#[test]
fn a_refused_plan_draws_nothing_and_changes_nothing() -> Result<(), Fault> {
    let state = started()?;
    refuse(
        &state,
        &[attack(0, 4), attack(0, 5)],
        SimError::DuplicateActor { slot: 0 },
    )?;
    refuse(
        &state,
        &[attack(0, 4), attack(4, 5)],
        SimError::InvalidTarget { slot: 5 },
    )?;
    refuse(
        &state,
        &[attack(0, 4); 9],
        SimError::TooManyActions { count: 9, max: 8 },
    )?;
    let asleep = ailments::sleep_and_blows().up_to(1).play()?.state;
    refuse(
        &asleep,
        &[attack(0, 4), cast(4, 9, 0)],
        SimError::UnknownSkill {
            slot: 4,
            tokugi_id: 9,
        },
    )?;
    let fallen = items::revival().up_to(1).play()?.state;
    refuse(
        &fallen,
        &[attack(0, 4), attack(1, 4)],
        SimError::FallenActor { slot: 1 },
    )
}

fn think_in(state: &mut BattleState, tables: &Tables, slots: &[u8]) -> Result<BattleLog, Fault> {
    let mut minds = [None; 8];
    for &slot in slots {
        minds[usize::from(slot)] = Some(AiMind::default());
    }
    let mut log = BattleLog::new();
    log.push(LogEvent::Left { target: 6 })?;
    let minds = TurnMinds {
        tables: tables.minds()?,
        minds,
    };
    let orders = [attack(4, 0), attack(5, 0)];
    let outcome = resolve_turn_with_minds(state, &orders, &minds, &tables.rules()?, &mut log);
    outcome.map(|_| ()).or_else(|error| match error {
        SimError::MissingCatalog { name: "AiTables" } | SimError::DuplicateActor { slot: 4 } => {
            Ok(())
        }
        error => Err(error),
    })?;
    Ok(log)
}

#[test]
fn an_error_during_a_turn_leaves_the_state_and_an_empty_log() -> Result<(), Fault> {
    let teams = [vec![fighter(&[1]), fighter(&[9])], vec![fighter(&[]); 2]];
    let start = Scene::new("foreign", (5, 0x5A5A_5A5A), teams).start()?;
    let mut tables = Tables::synthetic();
    let mut played = start;
    assert_ne!(think_in(&mut played, &tables, &[0, 1])?, BattleLog::new());
    assert_eq!(played.turn(), 1);
    tables.action[9] = 200;
    let mut state = start;
    assert_eq!(think_in(&mut state, &tables, &[0, 1])?, BattleLog::new());
    assert_eq!(state, start);
    Ok(())
}

#[test]
fn an_error_after_the_first_events_empties_the_log_too() -> Result<(), Fault> {
    let tireless = FighterSpec {
        traits: Traits::from_bits(Traits::DOUBLE_ACTION).ok_or("known trait")?,
        ..fighter(&[1, 183])
    };
    let teams = [vec![tireless], vec![fighter(&[])]];
    let prepared = Scene::new("tireless", (5, 0x5A5A_5A5A), teams)
        .turn(&[cast(0, 183, 0), defend(4)])
        .play()?
        .state;
    let play = |state: &mut BattleState, tables: &Tables| -> Result<_, Fault> {
        let mut minds = [None; 8];
        minds[0] = Some(AiMind::default());
        let minds = TurnMinds {
            tables: tables.minds()?,
            minds,
        };
        let mut log = BattleLog::new();
        let orders = [defend(4)];
        let outcome = resolve_turn_with_minds(state, &orders, &minds, &tables.rules()?, &mut log);
        Ok((outcome.map(|_| ()), log))
    };
    let mut tables = Tables::synthetic();
    let (outcome, log) = play(&mut { prepared }, &tables)?;
    assert_eq!(outcome, Ok(()));
    let acts = |event: &&LogEvent| matches!(event, LogEvent::ActionStarted { actor: 0, .. });
    assert_eq!(log.as_slice().iter().filter(acts).count(), 2);
    tables.action[1] = 200;
    let mut state = prepared;
    let name = "AiTables";
    let refused = (Err(SimError::MissingCatalog { name }), BattleLog::new());
    assert_eq!(play(&mut state, &tables)?, refused);
    assert_eq!(state, prepared);
    Ok(())
}

#[test]
fn a_fighter_that_thinks_takes_no_order() -> Result<(), Fault> {
    let start = started()?;
    let mut state = start;
    let log = think_in(&mut state, &Tables::synthetic(), &[0, 4])?;
    assert_eq!((state, log), (start, BattleLog::new()));
    Ok(())
}

#[test]
fn a_side_orders_each_of_its_own_fighters_once() -> Result<(), Fault> {
    let state = started()?;
    let tables = Tables::synthetic();
    let rules = tables.rules()?;
    let check = |side, orders: &[BattleOrder]| validate_orders(&state, side, orders, &rules);
    let (first, second) = ([attack(0, 4), give(3, 1, 0)], [attack(4, 0), defend(5)]);
    assert_eq!(check(0, &first), Ok(()));
    assert_eq!(check(0, &[attack(0, 4)]), Ok(()));
    assert_eq!(check(1, &second), Ok(()));
    let missing = |slot| Err(SimError::MissingOrder { slot });
    assert_eq!(check(0, &[]), missing(0));
    assert_eq!(check(0, &[give(3, 1, 0)]), missing(0));
    assert_eq!(check(1, &[defend(5)]), missing(4));
    assert_eq!(check(1, &[defend(4)]), missing(5));
    let foreign = |slot| Err(SimError::OtherSide { slot });
    assert_eq!(check(1, &first), foreign(0));
    assert_eq!(check(0, &second), foreign(4));
    assert_eq!(check(0, &[attack(0, 4), attack(4, 0)]), foreign(4));
    assert_eq!(check(0, &[cast(4, 9, 0)]), foreign(4));
    assert_eq!(check(0, &[attack(6, 0)]), foreign(6));
    assert_eq!(check(1, &[give(3, 1, 0)]), foreign(3));
    for side in [2, u8::MAX] {
        let unknown = Err(SimError::InvalidSide { side });
        assert_eq!(check(side, &first), unknown);
        assert_eq!(check(side, &[]), unknown);
    }
    let invalid = Err(SimError::InvalidSlot { slot: 8 });
    assert_eq!(check(0, &[attack(8, 4)]), invalid);
    let twice = |slot| Err(SimError::DuplicateActor { slot });
    assert_eq!(check(0, &[attack(0, 4), defend(0)]), twice(0));
    let herbs = [give(3, 1, 0), attack(0, 4), give(3, 1, 0)];
    assert_eq!(check(0, &herbs), twice(3));
    assert_eq!(check(1, &[defend(4), defend(5), defend(4)]), twice(4));
    let unknown = SimError::UnknownSkill {
        slot: 0,
        tokugi_id: 9,
    };
    assert_eq!(check(0, &[give(3, 1, 0), cast(0, 9, 4)]), Err(unknown));
    let mut turn = state;
    let orders = [first, second].concat();
    resolve_turn(&mut turn, &orders, &rules, &mut BattleLog::new())?;
    Ok(())
}

#[test]
fn a_fallen_fighter_needs_no_order() -> Result<(), Fault> {
    let tables = Tables::synthetic();
    let rules = tables.rules()?;
    let fallen = items::revival().up_to(1).play()?.state;
    let standing: Vec<u8> = (0..3)
        .filter(|&slot| fallen.foe_view(slot).is_some_and(|view| view.alive))
        .collect();
    assert_eq!(standing, [0, 2]);
    let orders = [defend(0), defend(2)];
    assert_eq!(validate_orders(&fallen, 0, &orders, &rules), Ok(()));
    let over = turns::victory_stops_the_turn().play()?.state;
    for side in [0, 1] {
        let refused = Err(SimError::BattleOver);
        assert_eq!(validate_orders(&over, side, &[], &rules), refused);
    }
    Ok(())
}

#[test]
fn a_built_in_action_is_not_ordered_as_a_skill() -> Result<(), Fault> {
    let state = started()?;
    let tables = Tables::synthetic();
    let rules = tables.rules()?;
    for (tokugi_id, target, kind) in [
        (0, 4, ActionKind::Attack),
        (218, 0, ActionKind::Defend),
        (220, 0, ActionKind::PsycheUp),
    ] {
        assert_eq!(ActionKind::from_skill(tokugi_id), kind);
        assert!(rules.supports(kind));
        assert!(!rules.supports(ActionKind::Skill(tokugi_id)));
        let named = verdict(&state, cast(0, tokugi_id, target))?;
        assert_eq!(named, Err(SimError::UnknownSkill { slot: 0, tokugi_id }));
        assert_eq!(verdict(&state, order(0, target, kind))?, Ok(()));
    }
    Ok(())
}

#[test]
fn a_finished_battle_accepts_no_more_orders() -> Result<(), Fault> {
    let over = turns::victory_stops_the_turn().play()?.state;
    refuse(&over, &[attack(0, 4)], SimError::BattleOver)
}

#[test]
fn a_standing_fighter_without_an_order_refuses_the_turn() -> Result<(), Fault> {
    let state = started()?;
    let whole = [attack(0, 4), attack(4, 0), attack(5, 0)];
    let missing = |slot| SimError::MissingOrder { slot };
    refuse(&state, &[], missing(0))?;
    refuse(&state, &whole[1..], missing(0))?;
    refuse(&state, &[whole[0], whole[2]], missing(4))?;
    refuse(&state, &whole[..2], missing(5))?;
    refuse(&state, &[whole[0], give(3, 1, 0)], missing(4))?;
    let tables = Tables::synthetic();
    let mut next = state;
    resolve_turn(&mut next, &whole, &tables.rules()?, &mut BattleLog::new())?;
    assert_eq!(next.turn(), 1);
    Ok(())
}

#[test]
fn support_covers_every_family_and_nothing_else() -> Result<(), Fault> {
    let tables = Tables::synthetic();
    let rules = tables.rules()?;
    for row in crate::fixture::catalog::SKILLS {
        assert!(rules.supports(ActionKind::from_skill(row.id)), "{}", row.id);
    }
    for row in crate::fixture::catalog::ITEMS {
        assert!(rules.supports(ActionKind::Item(row.id)), "{}", row.id);
    }
    assert!(!rules.supports(ActionKind::Skill(3)));
    assert!(!rules.supports(ActionKind::Item(5)));
    assert!(!rules.supports(ActionKind::Item(40)));
    Ok(())
}

#[test]
fn formulas_run_from_zero_to_two_hundred_and_seven() -> Result<(), Fault> {
    let mut tables = Tables::synthetic();
    for formula in 0..=u8::MAX {
        tables.damage[3 * 8] = formula;
        tables.damage_items[5 * 8] = formula;
        let rules = tables.rules()?;
        let skill = !matches!(formula, 191..=205 | 208..);
        assert_eq!(rules.supports(ActionKind::Skill(3)), skill, "{formula}");
        let item = matches!(formula, 39 | 41 | 67 | 78 | 191..=205);
        assert_eq!(rules.supports(ActionKind::Item(5)), item, "{formula}");
    }
    Ok(())
}

#[test]
fn an_incomplete_catalog_makes_no_rules() -> Result<(), Fault> {
    let tables = Tables::synthetic();
    let build = |damage, tokugi| -> Result<_, Fault> {
        let (damage, tokugi) = (DamageTable::parse(damage)?, TokugiTable::parse(tokugi)?);
        Ok(BattleRules::new(damage, tokugi, &tables.minds()?).map(|_| ()))
    };
    let short = |name| Err(SimError::IncompleteCatalog { name, rows: 255 });
    let (damage, tokugi) = (&tables.damage[..], &tables.tokugi[..]);
    assert_eq!(build(damage, tokugi)?, Ok(()));
    assert_eq!(build(&damage[..255 * 8], tokugi)?, short("DamageTbl"));
    assert_eq!(build(damage, &tokugi[..255 * 40])?, short("TokugiDataTbl"));
    Ok(())
}

#[test]
fn an_unknown_aiming_routine_makes_no_rules() -> Result<(), Fault> {
    let refusal = |name, rows| Err(SimError::IncompleteCatalog { name, rows });
    let build = |tables: &Tables| -> Result<_, Fault> {
        let damage = DamageTable::parse(&tables.damage)?;
        let tokugi = TokugiTable::parse(&tables.tokugi)?;
        Ok(BattleRules::new(damage, tokugi, &tables.minds()?).map(|_| ()))
    };
    let mut tables = Tables::synthetic();
    tables.aims_by_wit[7 * 5 + 4] = 148;
    assert_eq!(build(&tables)?, Ok(()));
    tables.aims_by_wit[7 * 5 + 4] = 149;
    assert_eq!(build(&tables)?, refusal("AI_TargetSelectAllyTbl", 7));
    let mut tables = Tables::synthetic();
    tables.aims_by_instinct[255 * 3 + 2] = u8::MAX;
    assert_eq!(build(&tables)?, refusal("AI_TargetSelectEnemyTbl", 255));
    Ok(())
}

#[test]
fn a_foe_script_holds_known_skills_a_pattern_and_an_instinct() -> Result<(), Fault> {
    let mut state = started()?;
    let before = state;
    let mind = |pattern, instinct| FoeScript {
        pattern,
        instinct,
        ..FoeScript::default()
    };
    let refused = Err(SimError::InvalidMind { slot: 4 });
    assert_eq!(state.set_script(4, mind(7, 0)), refused);
    assert_eq!(state.set_script(4, mind(0, 3)), refused);
    let nobody = Err(SimError::InactiveSlot { slot: 3 });
    assert_eq!(state.set_script(3, mind(0, 0)), nobody);
    let stranger = FoeScript {
        actions: [0, 0, 0, 0, 0, 199],
        ..FoeScript::default()
    };
    let unknown = Err(SimError::UnknownSkill {
        slot: 4,
        tokugi_id: 199,
    });
    assert_eq!(state.set_script(4, stranger), unknown);
    assert_eq!(state, before);
    assert_eq!(state.set_script(4, mind(6, 2)), Ok(()));
    assert_ne!(state.state_digest(), before.state_digest());
    Ok(())
}

#[test]
fn a_catalog_supports_every_skill_the_engine_imposes() -> Result<(), Fault> {
    let imposed = [0, 218, 220, 233, 234, 235, 244, 245];
    for tokugi_id in 0..=u8::MAX {
        let mut tables = Tables::synthetic();
        tables.damage[usize::from(tokugi_id) * 8] = 250;
        let made = BattleRules::new(
            DamageTable::parse(&tables.damage)?,
            TokugiTable::parse(&tables.tokugi)?,
            &tables.minds()?,
        );
        let expected = if imposed.contains(&tokugi_id) {
            Err(SimError::UnsupportedFormula {
                tokugi_id,
                formula: 250,
            })
        } else {
            Ok(())
        };
        assert_eq!(made.map(|_| ()), expected, "{tokugi_id}");
    }
    Ok(())
}

#[test]
fn an_item_needs_the_item_catalog() -> Result<(), Fault> {
    let tables = Tables::synthetic();
    let bare = BattleRules::new(
        DamageTable::parse(&tables.damage)?,
        TokugiTable::parse(&tables.tokugi)?,
        &tables.minds()?,
    )?;
    assert_eq!(
        validate_order(&started()?, &give(3, 1, 0), &bare),
        Err(SimError::MissingCatalog { name: "ItemTbl" })
    );
    Ok(())
}

#[test]
fn every_validated_plan_of_the_scenes_resolves() -> Result<(), Fault> {
    let tables = Tables::synthetic();
    let rules = tables.rules()?;
    for scene in scenes::all() {
        let mut state = scene.start()?;
        for orders in &scene.turns {
            for order in orders {
                assert_eq!(
                    validate_order(&state, order, &rules),
                    Ok(()),
                    "{}: {order:?}",
                    scene.name
                );
            }
            scene.resolve(&mut state, orders, &tables, &mut BattleLog::new())?;
        }
    }
    Ok(())
}
