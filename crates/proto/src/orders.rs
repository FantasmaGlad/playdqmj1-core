use playdqmj1_sim::{ActionKind, BattleOrder, SIDE_SLOTS};

use crate::codec::{Reader, Writer};
use crate::error::ProtoError;
use crate::sides::{check_item_slot, check_slot};

const KIND_SHIFT: u8 = 3;
const TARGET_MASK: u8 = (1 << KIND_SHIFT) - 1;
const ATTACK: u8 = 0;
const DEFEND: u8 = 1;
const PSYCHE_UP: u8 = 2;
const SKILL: u8 = 3;
const ITEM: u8 = 4;
const FILLER: BattleOrder = BattleOrder {
    actor: 0,
    target: 0,
    kind: ActionKind::Attack,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OrderList {
    orders: [BattleOrder; SIDE_SLOTS],
    count: u8,
}

fn check_actor(order: BattleOrder) -> Result<u8, ProtoError> {
    match order.kind {
        ActionKind::Item(_) => check_item_slot(order.actor),
        _ => check_slot(order.actor),
    }
}

impl OrderList {
    pub fn new(orders: &[BattleOrder]) -> Result<Self, ProtoError> {
        let invalid = ProtoError::InvalidOrderCount {
            count: orders.len(),
            max: SIDE_SLOTS,
        };
        if orders.is_empty() {
            return Err(invalid);
        }
        for order in orders {
            check_actor(*order)?;
            check_slot(order.target)?;
        }
        let mut list = Self {
            orders: [FILLER; SIDE_SLOTS],
            count: u8::try_from(orders.len()).map_err(|_| invalid)?,
        };
        list.orders
            .get_mut(..orders.len())
            .ok_or(invalid)?
            .copy_from_slice(orders);
        Ok(list)
    }

    pub fn as_slice(&self) -> &[BattleOrder] {
        &self.orders[..usize::from(self.count)]
    }
}

pub(crate) fn write_orders(w: &mut Writer<'_>, orders: &OrderList) -> Result<(), ProtoError> {
    w.write_u8(orders.count)?;
    for order in orders.as_slice() {
        w.write_u8(order.actor)?;
        write_action(w, order.target, order.kind)?;
    }
    Ok(())
}

pub(crate) fn read_orders(r: &mut Reader<'_>) -> Result<OrderList, ProtoError> {
    let count = usize::from(r.read_u8()?);
    let mut orders = [FILLER; SIDE_SLOTS];
    let used = orders
        .get_mut(..count)
        .ok_or(ProtoError::InvalidOrderCount {
            count,
            max: SIDE_SLOTS,
        })?;
    for order in &mut *used {
        let actor = r.read_u8()?;
        let (target, kind) = read_action(r)?;
        *order = BattleOrder {
            actor,
            target,
            kind,
        };
    }
    OrderList::new(used)
}

pub(crate) fn write_action(
    w: &mut Writer<'_>,
    target: u8,
    kind: ActionKind,
) -> Result<(), ProtoError> {
    let (code, id) = match kind {
        ActionKind::Attack => (ATTACK, None),
        ActionKind::Defend => (DEFEND, None),
        ActionKind::PsycheUp => (PSYCHE_UP, None),
        ActionKind::Skill(id) => (SKILL, Some(id)),
        ActionKind::Item(id) => (ITEM, Some(id)),
    };
    w.write_u8(check_slot(target)? | (code << KIND_SHIFT))?;
    id.map_or(Ok(()), |id| w.write_u8(id))
}

pub(crate) fn read_action(r: &mut Reader<'_>) -> Result<(u8, ActionKind), ProtoError> {
    let packed = r.read_u8()?;
    let target = check_slot(packed & TARGET_MASK)?;
    let kind = match packed >> KIND_SHIFT {
        ATTACK => ActionKind::Attack,
        DEFEND => ActionKind::Defend,
        PSYCHE_UP => ActionKind::PsycheUp,
        SKILL => ActionKind::Skill(r.read_u8()?),
        ITEM => ActionKind::Item(r.read_u8()?),
        code => return Err(ProtoError::InvalidActionKind(code)),
    };
    Ok((target, kind))
}
