use crate::amount::saturate_i16;
use crate::deed::Deed;
use crate::engine::Engine;
use crate::error::SimError;
use crate::prng::BattlePrng;
use crate::report::{BattleLog, LogEvent};
use crate::rules::{BattleRules, SKILL_ATTACK};
use crate::state::{BattleState, MAX_SLOTS, side_of};

pub const SCOUT_MAX_BP: u16 = 10_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScoutTarget {
    pub slot: u8,
    pub rate: u8,
    pub owned_count: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScoutOdds {
    pub rate: u8,
    pub owned_count: u16,
    pub initial_hp: u16,
    pub hp: u16,
    pub max_hp: u16,
    pub target_attack: u16,
    pub scout_attack: u16,
}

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

pub fn eval_scout_contribution_bp(damage: i16, odds: &ScoutOdds) -> u16 {
    match odds.rate {
        0 => return 0,
        u8::MAX => return SCOUT_MAX_BP,
        _ => {}
    }
    let max_hp = i32::from(odds.max_hp);
    let attack = i32::from(odds.scout_attack);
    if odds.initial_hp == 0 || max_hp == 0 || attack == 0 || damage <= 0 {
        return 0;
    }
    let scaled = (i32::from(damage) * 100) / 3;
    let raw_bp = (i32::from(odds.rate) * scaled) / i32::from(odds.initial_hp);
    let missing_share = ((max_hp - i32::from(odds.hp)).max(0) * 100) / max_hp;
    let attack_share = (i32::from(odds.target_attack) * 100) / attack;
    let weakness = if attack_share > 150 {
        0
    } else {
        (missing_share / 3) + 100
    };
    let boosted = (i64::from(apply_scout_curve(raw_bp)) * i64::from(weakness)) / 100;
    let shared = boosted / (i64::from(odds.owned_count) + 1);
    u16::try_from(shared.clamp(0, i64::from(SCOUT_MAX_BP))).unwrap_or(0)
}

pub fn roll_scout_success(total_bp: u16, prng: &mut BattlePrng, synced: bool) -> ScoutResult {
    let raw_bp = total_bp.min(SCOUT_MAX_BP);
    let rounded_bp = if raw_bp >= 9_901 {
        (raw_bp.div_ceil(100) * 100).min(SCOUT_MAX_BP)
    } else {
        raw_bp
    };
    let roll = u16::try_from(prng.next_u32(synced) % u32::from(SCOUT_MAX_BP)).unwrap_or(0);
    ScoutResult {
        raw_bp,
        rounded_bp,
        roll,
        succeeded: roll < rounded_bp,
    }
}

fn validate_party(state: &BattleState, party: &[u8], target: u8) -> Result<(), SimError> {
    let mut called = [false; MAX_SLOTS];
    for &slot in party {
        state.occupied(slot)?;
        if side_of(slot) == side_of(target) {
            return Err(SimError::InvalidTarget { slot: target });
        }
        let seen = called
            .get_mut(usize::from(slot))
            .ok_or(SimError::InvalidSlot { slot })?;
        if core::mem::replace(seen, true) {
            return Err(SimError::DuplicateActor { slot });
        }
    }
    if state.occupied(target)?.is_up() {
        Ok(())
    } else {
        Err(SimError::InactiveSlot { slot: target })
    }
}

pub fn resolve_scout_attempt(
    state: &mut BattleState,
    party: &[u8],
    target: ScoutTarget,
    rules: &BattleRules<'_>,
    log: &mut BattleLog,
) -> Result<ScoutResult, SimError> {
    rules.require_complete()?;
    validate_party(state, party, target.slot)?;
    let mut next = *state;
    log.clear();
    let mut engine = Engine {
        state: &mut next,
        rules,
        log,
        chosen: [SKILL_ATTACK; MAX_SLOTS],
    };
    let mut total_bp = 0u16;
    for &slot in party {
        total_bp = total_bp
            .saturating_add(engine.scout_share(slot, target)?)
            .min(SCOUT_MAX_BP);
    }
    let synced = next.mode.uses_synced_prng();
    let result = roll_scout_success(total_bp, &mut next.prng, synced);
    log.push(LogEvent::ScoutAttempted {
        target: target.slot,
        chance_bp: result.raw_bp,
        succeeded: result.succeeded,
    })?;
    *state = next;
    Ok(result)
}

impl Engine<'_, '_> {
    fn scout_share(&mut self, slot: u8, target: ScoutTarget) -> Result<u16, SimError> {
        if !self.is_up(slot) {
            return Ok(0);
        }
        let mut deed = Deed::new(slot, target.slot, self.rules.skill(SKILL_ATTACK)?);
        let damage = self.physical_blow(&mut deed, target.slot, false)?;
        let (scout, prey) = (self.fighter(slot), self.fighter(target.slot));
        Ok(eval_scout_contribution_bp(
            saturate_i16(damage),
            &ScoutOdds {
                rate: target.rate,
                owned_count: target.owned_count,
                initial_hp: prey.max_hp,
                hp: prey.hp,
                max_hp: prey.max_hp,
                target_attack: prey.current.attack,
                scout_attack: scout.current.attack,
            },
        ))
    }
}
