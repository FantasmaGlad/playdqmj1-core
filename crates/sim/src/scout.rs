use crate::damage::eval_physical_base;
use crate::error::SimError;
use crate::prng::BattlePrng;
use crate::rules::{BattleRules, TOKUGI_NORMAL_ATTACK};
use crate::state::{BattleState, Combatant};
use crate::transaction::commit_on_success;
use crate::turn::{ActionOutcome, BattleEvent, EventBuffer};

pub const SCOUT_MAX_BP: u16 = 10_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScoutResult {
    pub raw_bp: u16,
    pub rounded_bp: u16,
    pub roll: u16,
    pub succeeded: bool,
}

pub const fn apply_scout_curve(raw_bp: i32) -> i32 {
    if raw_bp <= 2_000 {
        raw_bp
    } else if raw_bp <= 3_000 {
        ((raw_bp * 4) / 5) + 400
    } else if raw_bp <= 4_000 {
        ((raw_bp * 3) / 5) + 1_000
    } else if raw_bp <= 5_000 {
        ((raw_bp * 2) / 5) + 1_800
    } else {
        (raw_bp / 5) + 2_800
    }
}

pub fn eval_scout_contribution_bp(
    damage: i16,
    attacker: &Combatant,
    target: &Combatant,
    owned_count: u16,
) -> u16 {
    if target.scout_rate == 0 {
        return 0;
    }
    if target.scout_rate == u8::MAX {
        return SCOUT_MAX_BP;
    }
    let base_hp = i32::from(target.scout_base_hp());
    let max_hp = i32::from(target.max_hp);
    let atk = i32::from(attacker.effective_attack());
    if base_hp <= 0 || max_hp <= 0 || atk <= 0 || damage <= 0 {
        return 0;
    }
    let scaled_dmg = (i32::from(damage) * 100) / 3;
    let raw_bp = (i32::from(target.scout_rate) * scaled_dmg) / base_hp;
    let curved = apply_scout_curve(raw_bp);
    let missing_pct = ((max_hp - i32::from(target.hp)).max(0) * 100) / max_hp;
    let target_atk_ratio = (i32::from(target.effective_attack()) * 100) / atk;
    let hp_mult = if target_atk_ratio > 150 {
        0
    } else {
        (missing_pct / 3) + 100
    };
    let scaled_bp = (i64::from(curved) * i64::from(hp_mult)) / 100;
    let final_bp = scaled_bp / (i64::from(owned_count) + 1);
    u16::try_from(final_bp.clamp(0, i64::from(SCOUT_MAX_BP))).unwrap_or(0)
}

pub fn roll_scout_success(total_bp: u16, prng: &mut BattlePrng, synced: bool) -> ScoutResult {
    let clamped = total_bp.min(SCOUT_MAX_BP);
    let rounded_u16 = if clamped >= 9_901 {
        let rounded_bp = u32::from(clamped).div_ceil(100) * 100;
        u16::try_from(rounded_bp.min(u32::from(SCOUT_MAX_BP))).unwrap_or(SCOUT_MAX_BP)
    } else {
        clamped
    };
    let roll = u16::try_from(prng.next_u32(synced) % u32::from(SCOUT_MAX_BP)).unwrap_or(0);
    ScoutResult {
        raw_bp: clamped,
        rounded_bp: rounded_u16,
        roll,
        succeeded: roll < rounded_u16,
    }
}

pub fn resolve_scout_attempt(
    state: &mut BattleState,
    party_slots: &[u8],
    target_slot: u8,
    owned_count: u16,
    rules: &BattleRules<'_>,
    events: &mut EventBuffer,
) -> Result<ScoutResult, SimError> {
    commit_on_success(state, events, |next, recorded| {
        run_scout_attempt(next, party_slots, target_slot, owned_count, rules, recorded)
    })
}

fn run_scout_attempt(
    state: &mut BattleState,
    party_slots: &[u8],
    target_slot: u8,
    owned_count: u16,
    rules: &BattleRules<'_>,
    events: &mut EventBuffer,
) -> Result<ScoutResult, SimError> {
    let target = *state.slot(target_slot)?;
    if !target.is_alive() {
        return Err(SimError::InactiveSlot { slot: target_slot });
    }
    let profile = rules.tokugi_profile(TOKUGI_NORMAL_ATTACK)?;
    let mut total_bp: u16 = 0;
    for &slot in party_slots {
        let actor = *state.slot(slot)?;
        if !actor.is_alive() {
            continue;
        }
        let dmg = eval_physical_base(&actor, &target, &profile, state.mode, slot, &mut state.prng);
        let contrib = eval_scout_contribution_bp(dmg, &actor, &target, owned_count);
        total_bp = total_bp.saturating_add(contrib).min(SCOUT_MAX_BP);
    }
    let synced = state.mode.uses_synced_prng();
    let result = roll_scout_success(total_bp, &mut state.prng, synced);
    let lead = party_slots.first().copied().unwrap_or(0);
    events.push(BattleEvent {
        actor: lead,
        target: target_slot,
        tokugi_id: TOKUGI_NORMAL_ATTACK,
        outcome: ActionOutcome::ScoutAttempt {
            percent_bp: result.raw_bp,
            succeeded: result.succeeded,
        },
        target_hp_after: target.hp,
    })?;
    Ok(result)
}
