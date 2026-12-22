use crate::error::SimError;
use crate::events::ActionKind;
use crate::family::Rule;
use crate::family::rider::Rider;
use crate::gate::{can_afford, mp_cost};
use crate::report::BattleOrder;
use crate::rules::BattleRules;
use crate::skill::{Skill, TargetSide};
use crate::state::{BattleState, MAX_SLOTS, item_slot, side_of};

pub fn validate_order(
    state: &BattleState,
    order: &BattleOrder,
    rules: &BattleRules<'_>,
) -> Result<(), SimError> {
    rules.require_complete()?;
    if state.winner().is_some() {
        return Err(SimError::BattleOver);
    }
    match order.kind {
        ActionKind::Item(item_id) => validate_item(state, *order, item_id, rules),
        kind => validate_skill(state, *order, kind, rules),
    }
}

fn validate_item(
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

fn validate_skill(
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
    if matches!(kind, ActionKind::Skill(_)) && !fighter.knows(tokugi_id) {
        return Err(SimError::UnknownSkill { slot, tokugi_id });
    }
    if state.mode().is_solo() && steals(&skill) {
        return Err(SimError::UnsupportedInSolo { tokugi_id });
    }
    let cost = mp_cost(fighter, &skill);
    if !can_afford(fighter, cost) {
        return Err(SimError::InsufficientMp {
            slot,
            required: u16::try_from(cost).unwrap_or(1),
            available: fighter.mp,
        });
    }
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

fn steals(skill: &Skill) -> bool {
    skill.rule.and_then(Rule::rider).is_some_and(Rider::steals)
}

pub fn validate_orders(
    state: &BattleState,
    side: u8,
    orders: &[BattleOrder],
    rules: &BattleRules<'_>,
) -> Result<(), SimError> {
    validate_distinct(state, orders, rules, |slot| {
        if side_of(slot) == usize::from(side) {
            Ok(())
        } else {
            Err(SimError::OtherSide { slot })
        }
    })
}

pub(crate) fn validate_plan(
    state: &BattleState,
    orders: &[BattleOrder],
    rules: &BattleRules<'_>,
) -> Result<(), SimError> {
    if orders.len() > MAX_SLOTS {
        return Err(SimError::TooManyActions {
            count: orders.len(),
            max: MAX_SLOTS,
        });
    }
    validate_distinct(state, orders, rules, |_| Ok(()))
}

fn validate_distinct(
    state: &BattleState,
    orders: &[BattleOrder],
    rules: &BattleRules<'_>,
    admit: impl Fn(u8) -> Result<(), SimError>,
) -> Result<(), SimError> {
    let mut acting = [false; MAX_SLOTS];
    for order in orders {
        let slot = order.actor;
        let seen = acting
            .get_mut(usize::from(slot))
            .ok_or(SimError::InvalidSlot { slot })?;
        admit(slot)?;
        validate_order(state, order, rules)?;
        if core::mem::replace(seen, true) {
            return Err(SimError::DuplicateActor { slot });
        }
    }
    Ok(())
}
