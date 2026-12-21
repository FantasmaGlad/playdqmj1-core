use crate::error::SimError;
use crate::prng::BattlePrng;
use crate::state::{BattleState, Combatant, MAX_SLOTS, StatKind, StatusFlags};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreActionGate {
    Proceed,
    Blocked,
    ConfusedTarget(u8),
}

pub fn roll_critical_ready(crit_denom: u8, prng: &mut BattlePrng, synced: bool) -> bool {
    let denom = match crit_denom {
        21 | 25 | 32 => u32::from(crit_denom),
        _ => 32,
    };
    prng.next_rem(synced, denom) == 0
}

pub fn roll_evasion(
    attacker: &Combatant,
    defender: &Combatant,
    prng: &mut BattlePrng,
    synced: bool,
) -> bool {
    if attacker.status.contains(StatusFlags::DAZZLE) {
        return prng.next_rem(synced, 2) < 1;
    }
    let denom = match defender.evasion_tier {
        0 => return false,
        1 => 8,
        _ => 4,
    };
    prng.next_rem(synced, denom) < 1
}

pub fn apply_status(target: &mut Combatant, status_bit: u16, duration: u8) -> bool {
    target.status.set(status_bit, true);
    let timer_idx = match status_bit {
        StatusFlags::SLEEP => Some(0),
        StatusFlags::PARALYSIS => Some(1),
        StatusFlags::CONFUSION => Some(2),
        StatusFlags::STUN => Some(3),
        _ => None,
    };
    if let Some(idx) = timer_idx {
        target.status_turns[idx] = duration.max(1);
    }
    true
}

pub fn apply_status_cure(target: &mut Combatant, mask: u16) -> bool {
    let cleared = target.status.clear_mask(mask);
    if (mask & StatusFlags::SLEEP) != 0 {
        target.status_turns[0] = 0;
    }
    if (mask & StatusFlags::PARALYSIS) != 0 {
        target.status_turns[1] = 0;
    }
    if (mask & StatusFlags::CONFUSION) != 0 {
        target.status_turns[2] = 0;
    }
    if (mask & StatusFlags::STUN) != 0 {
        target.status_turns[3] = 0;
    }
    cleared
}

pub fn apply_stat_stage_delta(target: &mut Combatant, stat: StatKind, delta: i8) -> i8 {
    target.stat_stages.apply_delta(stat, delta)
}

fn pick_random_living_slot(state: &mut BattleState, synced: bool) -> Option<u8> {
    let mut alive = [0u8; MAX_SLOTS];
    let mut count = 0usize;
    for (idx, unit) in state.combatants.iter().enumerate() {
        if unit.is_alive() {
            alive[count] = u8::try_from(idx).unwrap_or(0);
            count += 1;
        }
    }
    if count == 0 {
        return None;
    }
    let bound = u32::try_from(count).unwrap_or(1);
    let pick = usize::try_from(state.prng.next_rem(synced, bound)).unwrap_or(0);
    Some(alive[pick])
}

pub fn check_pre_action_status(
    state: &mut BattleState,
    slot: u8,
) -> Result<PreActionGate, SimError> {
    let synced = state.mode.uses_synced_prng();
    let status = state.slot(slot)?.status;
    if status.contains(StatusFlags::STUN) {
        let unit = state.slot_mut(slot)?;
        unit.status.set(StatusFlags::STUN, false);
        unit.status_turns[3] = 0;
        return Ok(PreActionGate::Blocked);
    }
    if status.contains(StatusFlags::SLEEP) {
        let wake = state.slot(slot)?.status_turns[0] <= 1 || state.prng.next_rem(synced, 3) == 0;
        if wake {
            apply_status_cure(state.slot_mut(slot)?, StatusFlags::SLEEP);
        } else {
            state.slot_mut(slot)?.status_turns[0] -= 1;
            return Ok(PreActionGate::Blocked);
        }
    }
    if status.contains(StatusFlags::PARALYSIS) {
        let cured = state.slot(slot)?.status_turns[1] <= 1 || state.prng.next_rem(synced, 4) == 0;
        if cured {
            apply_status_cure(state.slot_mut(slot)?, StatusFlags::PARALYSIS);
        } else {
            state.slot_mut(slot)?.status_turns[1] -= 1;
            return Ok(PreActionGate::Blocked);
        }
    }
    if status.contains(StatusFlags::CONFUSION) {
        if let Some(target) = pick_random_living_slot(state, synced) {
            return Ok(PreActionGate::ConfusedTarget(target));
        }
        return Ok(PreActionGate::Blocked);
    }
    Ok(PreActionGate::Proceed)
}

pub fn poison_tick_damage(unit: &Combatant) -> u16 {
    if !unit.is_alive() {
        return 0;
    }
    if unit.status.contains(StatusFlags::ENVENOM) {
        (unit.max_hp / 8).max(1)
    } else if unit.status.contains(StatusFlags::POISON) {
        (unit.max_hp / 16).max(1)
    } else {
        0
    }
}
