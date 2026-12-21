use crate::error::SimError;
use crate::events::{ActionKind, SlotAction};
use crate::rules::BattleRules;
use crate::state::BattleState;

pub(crate) fn require_active_slot(state: &BattleState, slot: u8) -> Result<(), SimError> {
    if !state.slot(slot)?.is_active() {
        return Err(SimError::InactiveSlot { slot });
    }
    Ok(())
}

pub(crate) fn mp_after_cost(state: &BattleState, slot: u8, cost: u16) -> Result<u16, SimError> {
    let available = state.slot(slot)?.mp;
    available.checked_sub(cost).ok_or(SimError::InsufficientMp {
        slot,
        required: cost,
        available,
    })
}

pub fn validate_action(
    state: &BattleState,
    action: &SlotAction,
    rules: &BattleRules<'_>,
) -> Result<(), SimError> {
    require_active_slot(state, action.actor)?;
    require_active_slot(state, action.target)?;
    if let ActionKind::Item(item_id) = action.kind {
        return rules.item_profile(item_id).map(|_| ());
    }
    let profile = rules.supported_tokugi(action.kind.tokugi_id())?;
    mp_after_cost(state, action.actor, profile.mp_cost).map(|_| ())
}
