use playdqmj1_sim::{BattleWinner, MAX_TEAM_SIZE, item_slot};

use crate::error::ProtoError;

pub const SPECTATOR_SIDE: u8 = 2;

const DRAW_CODE: u8 = 2;
const SIDE_SHIFT: u8 = 2;
const SLOT_INDEX_MASK: u8 = (1 << SIDE_SHIFT) - 1;

pub(crate) const fn side_of(slot: u8) -> u8 {
    slot >> SIDE_SHIFT
}

pub(crate) fn check_slot(slot: u8) -> Result<u8, ProtoError> {
    if side_of(slot) < SPECTATOR_SIDE && usize::from(slot & SLOT_INDEX_MASK) < MAX_TEAM_SIZE {
        Ok(slot)
    } else {
        Err(ProtoError::InvalidSlot(slot))
    }
}

pub(crate) fn check_item_slot(slot: u8) -> Result<u8, ProtoError> {
    let side = side_of(slot);
    if side < SPECTATOR_SIDE && slot == item_slot(side) {
        Ok(slot)
    } else {
        Err(ProtoError::InvalidSlot(slot))
    }
}

pub(crate) const fn check_side(side: u8) -> Result<u8, ProtoError> {
    if side < SPECTATOR_SIDE {
        Ok(side)
    } else {
        Err(ProtoError::InvalidSide(side))
    }
}

pub(crate) const fn check_viewer(viewer: u8) -> Result<u8, ProtoError> {
    if viewer <= SPECTATOR_SIDE {
        Ok(viewer)
    } else {
        Err(ProtoError::InvalidSide(viewer))
    }
}

pub(crate) const fn winner_code(winner: BattleWinner) -> Result<u8, ProtoError> {
    match winner {
        BattleWinner::Side(side) => check_side(side),
        BattleWinner::Draw => Ok(DRAW_CODE),
    }
}

pub(crate) const fn winner_from_code(code: u8) -> Result<BattleWinner, ProtoError> {
    match code {
        0 | 1 => Ok(BattleWinner::Side(code)),
        DRAW_CODE => Ok(BattleWinner::Draw),
        _ => Err(ProtoError::InvalidSide(code)),
    }
}
