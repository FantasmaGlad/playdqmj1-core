use crate::ai::AiMind;
use crate::error::SimError;
use crate::events::ActionKind;
use crate::family::Rule;
use crate::family::rider::Rider;
use crate::gate::{can_afford, mp_cost};
use crate::report::BattleOrder;
use crate::rules::BattleRules;
use crate::skill::{Skill, TargetSide};
use crate::state::{BattleState, MAX_SLOTS, SIDE_COUNT, item_slot, side_of};

pub fn validate_order(
    state: &BattleState,
    order: &BattleOrder,
    rules: &BattleRules<'_>,
) -> Result<(), SimError> {
    check_running(state)?;
    check_order(state, *order, rules)?;
    check_price(state, *order, rules)
}

pub fn validate_orders(
    state: &BattleState,
    side: u8,
    orders: &[BattleOrder],
    rules: &BattleRules<'_>,
) -> Result<(), SimError> {
    if usize::from(side) >= SIDE_COUNT {
        return Err(SimError::InvalidSide { side });
    }
    check_running(state)?;
    let ordered = check_distinct(orders, |order| {
        if side_of(order.actor) != usize::from(side) {
            return Err(SimError::OtherSide { slot: order.actor });
        }
        check_order(state, order, rules)?;
        check_price(state, order, rules)
    })?;
    check_complete(state, ordered, |slot| side_of(slot) == usize::from(side))
}

pub(crate) fn validate_plan(
    state: &BattleState,
    orders: &[BattleOrder],
    rules: &BattleRules<'_>,
    minds: &[Option<AiMind>; MAX_SLOTS],
) -> Result<(), SimError> {
    if orders.len() > MAX_SLOTS {
        return Err(SimError::TooManyActions {
            count: orders.len(),
            max: MAX_SLOTS,
        });
    }
    check_running(state)?;
    let mut ordered = check_distinct(orders, |order| check_order(state, order, rules))?;
    for ((slot, ordered), mind) in (0u8..).zip(&mut ordered).zip(minds) {
        if mind.is_some() && core::mem::replace(ordered, true) {
            return Err(SimError::DuplicateActor { slot });
        }
    }
    check_complete(state, ordered, |_| true)
}

pub(crate) fn check_running(state: &BattleState) -> Result<(), SimError> {
    if state.winner().is_some() {
        Err(SimError::BattleOver)
    } else {
        Ok(())
    }
}

fn check_distinct(
    orders: &[BattleOrder],
    judge: impl Fn(BattleOrder) -> Result<(), SimError>,
) -> Result<[bool; MAX_SLOTS], SimError> {
    let mut ordered = [false; MAX_SLOTS];
    for order in orders {
        let slot = order.actor;
        let seen = ordered
            .get_mut(usize::from(slot))
            .ok_or(SimError::InvalidSlot { slot })?;
        judge(*order)?;
        if core::mem::replace(seen, true) {
            return Err(SimError::DuplicateActor { slot });
        }
    }
    Ok(ordered)
}

fn check_complete(
    state: &BattleState,
    ordered: [bool; MAX_SLOTS],
    concerned: impl Fn(u8) -> bool,
) -> Result<(), SimError> {
    let members = (0u8..).zip(&state.fighters).zip(ordered);
    for ((slot, fighter), ordered) in members {
        if fighter.is_up() && concerned(slot) && !ordered {
            return Err(SimError::MissingOrder { slot });
        }
    }
    Ok(())
}

pub(crate) fn check_order(
    state: &BattleState,
    order: BattleOrder,
    rules: &BattleRules<'_>,
) -> Result<(), SimError> {
    match order.kind {
        ActionKind::Item(item_id) => check_item(state, order, item_id, rules),
        kind => check_skill(state, order, kind, rules),
    }
}

fn check_item(
    state: &BattleState,
    order: BattleOrder,
    item_id: u8,
    rules: &BattleRules<'_>,
) -> Result<(), SimError> {
    let slot = order.actor;
    if usize::from(slot) >= MAX_SLOTS {
        return Err(SimError::InvalidSlot { slot });
    }
    let side = side_of(slot);
    if slot != item_slot(u8::from(side != 0)) {
        return Err(SimError::NotAnItemSlot { slot });
    }
    rules.item(item_id)?;
    if state.sides[side].items.count(item_id) == 0 {
        return Err(SimError::ItemUnavailable { item_id });
    }
    state.occupied(order.target)?;
    if side_of(order.target) != side {
        return Err(SimError::InvalidTarget { slot: order.target });
    }
    Ok(())
}

fn check_skill(
    state: &BattleState,
    order: BattleOrder,
    kind: ActionKind,
    rules: &BattleRules<'_>,
) -> Result<(), SimError> {
    let slot = order.actor;
    let fighter = state.occupied(slot)?;
    if !fighter.is_up() {
        return Err(SimError::FallenActor { slot });
    }
    let tokugi_id = kind.skill_id().ok_or(SimError::NotAnItemSlot { slot })?;
    let skill = rules.supported_skill(tokugi_id)?;
    let known = !matches!(kind, ActionKind::Skill(_)) || fighter.knows(tokugi_id);
    if !known || !kind.is_canonical() {
        return Err(SimError::UnknownSkill { slot, tokugi_id });
    }
    check_theft(state, &skill)?;
    state.occupied(order.target)?;
    let same_side = side_of(order.target) == side_of(slot);
    let reachable = match skill.aim {
        TargetSide::Own => order.target == slot,
        TargetSide::Ally => same_side,
        TargetSide::Foe => !same_side,
        TargetSide::Either => true,
    };
    if reachable {
        Ok(())
    } else {
        Err(SimError::InvalidTarget { slot: order.target })
    }
}

fn check_price(
    state: &BattleState,
    order: BattleOrder,
    rules: &BattleRules<'_>,
) -> Result<(), SimError> {
    let Some(tokugi_id) = order.kind.skill_id() else {
        return Ok(());
    };
    let slot = order.actor;
    let fighter = state.occupied(slot)?;
    let cost = mp_cost(fighter, &rules.supported_skill(tokugi_id)?);
    if can_afford(fighter, cost) {
        return Ok(());
    }
    Err(SimError::InsufficientMp {
        slot,
        required: u16::try_from(cost).unwrap_or(1),
        available: fighter.mp,
    })
}

fn check_theft(state: &BattleState, skill: &Skill) -> Result<(), SimError> {
    let steals = skill.rule.and_then(Rule::rider).is_some_and(Rider::steals);
    if steals && state.mode().is_solo() {
        return Err(SimError::UnsupportedInSolo {
            tokugi_id: skill.id,
        });
    }
    Ok(())
}

pub(crate) fn is_playable(state: &BattleState, tokugi_id: u8, rules: &BattleRules<'_>) -> bool {
    rules
        .supported_skill(tokugi_id)
        .is_ok_and(|skill| check_theft(state, &skill).is_ok())
}
