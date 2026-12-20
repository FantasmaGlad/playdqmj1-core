use crate::damage::{
    ResistanceOutcome, apply_resistance_and_guard, eval_critical_base, eval_physical_base,
    eval_spell_base,
};
use crate::error::SimError;
use crate::rules::{
    BattleRules, FLAG_CRIT_ALLOWED, FormulaKind, TOKUGI_DEFEND, TOKUGI_NORMAL_ATTACK,
};
use crate::state::{BattleState, CombatantFlags};

pub const MAX_TURN_EVENTS: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionKind {
    Attack,
    Defend,
    Skill(u8),
}

impl ActionKind {
    pub const fn tokugi_id(self) -> u8 {
        match self {
            Self::Attack => TOKUGI_NORMAL_ATTACK,
            Self::Defend => TOKUGI_DEFEND,
            Self::Skill(id) => id,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlotAction {
    pub actor: u8,
    pub target: u8,
    pub kind: ActionKind,
    pub critical: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionOutcome {
    HitDamage { amount: u16 },
    CriticalDamage { amount: u16 },
    Absorbed { amount: u16 },
    Bounced { amount: u16 },
    Immune,
    Guarded,
    SkippedDead,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BattleEvent {
    pub actor: u8,
    pub target: u8,
    pub tokugi_id: u8,
    pub outcome: ActionOutcome,
    pub target_hp_after: u16,
}

impl Default for BattleEvent {
    fn default() -> Self {
        Self {
            actor: 0,
            target: 0,
            tokugi_id: 0,
            outcome: ActionOutcome::SkippedDead,
            target_hp_after: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EventBuffer {
    events: [BattleEvent; MAX_TURN_EVENTS],
    len: usize,
}

impl Default for EventBuffer {
    fn default() -> Self {
        Self::new()
    }
}

impl EventBuffer {
    pub const fn new() -> Self {
        Self {
            events: [BattleEvent {
                actor: 0,
                target: 0,
                tokugi_id: 0,
                outcome: ActionOutcome::SkippedDead,
                target_hp_after: 0,
            }; MAX_TURN_EVENTS],
            len: 0,
        }
    }

    pub fn clear(&mut self) {
        self.len = 0;
    }

    pub fn push(&mut self, event: BattleEvent) -> Result<(), SimError> {
        if self.len >= MAX_TURN_EVENTS {
            return Err(SimError::EventBufferFull {
                capacity: MAX_TURN_EVENTS,
            });
        }
        self.events[self.len] = event;
        self.len += 1;
        Ok(())
    }

    pub fn as_slice(&self) -> &[BattleEvent] {
        &self.events[..self.len]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TurnSummary {
    pub turn: u16,
    pub pre_digest: u64,
    pub post_digest: u64,
    pub prng_draws: u32,
    pub events_written: usize,
}

fn validate_active_slot(state: &BattleState, slot: u8) -> Result<(), SimError> {
    let unit = state.slot(slot)?;
    if !unit.is_active() {
        return Err(SimError::InactiveSlot { slot });
    }
    Ok(())
}

fn apply_hp_delta(
    state: &mut BattleState,
    slot: u8,
    outcome: ResistanceOutcome,
    critical: bool,
) -> Result<(ActionOutcome, u16), SimError> {
    let target = state.slot_mut(slot)?;
    match outcome {
        ResistanceOutcome::Damage(raw) => {
            let dmg = u16::try_from(raw).unwrap_or(0);
            target.hp = target.hp.saturating_sub(dmg);
            if dmg > 0 {
                target.flags.set(CombatantFlags::WAKE_ON_DAMAGE, false);
            }
            let ev = if critical {
                ActionOutcome::CriticalDamage { amount: dmg }
            } else {
                ActionOutcome::HitDamage { amount: dmg }
            };
            Ok((ev, target.hp))
        }
        ResistanceOutcome::Absorbed(raw) => {
            let heal = u16::try_from(raw).unwrap_or(0);
            target.hp = target.hp.saturating_add(heal).min(target.max_hp);
            Ok((ActionOutcome::Absorbed { amount: heal }, target.hp))
        }
        ResistanceOutcome::Bounced(raw) => {
            let amt = u16::try_from(raw).unwrap_or(0);
            Ok((ActionOutcome::Bounced { amount: amt }, target.hp))
        }
        ResistanceOutcome::Immune => Ok((ActionOutcome::Immune, target.hp)),
    }
}

fn evaluate_formula(
    state: &mut BattleState,
    actor: &crate::state::Combatant,
    defender: &crate::state::Combatant,
    action: SlotAction,
    profile: &crate::rules::TokugiProfile,
    is_crit: bool,
) -> Result<i16, SimError> {
    match profile.formula {
        FormulaKind::Physical if is_crit => Ok(eval_critical_base(
            actor,
            defender,
            profile,
            state.mode,
            action.actor,
            state.enemy_side_bit,
            &mut state.prng,
        )),
        FormulaKind::Physical => Ok(eval_physical_base(
            actor,
            defender,
            profile,
            state.mode,
            action.actor,
            &mut state.prng,
        )),
        FormulaKind::Spell => Ok(eval_spell_base(
            actor,
            defender,
            profile,
            state.mode,
            action.actor,
            state.enemy_side_bit,
            &mut state.prng,
        )),
        FormulaKind::Defend => Ok(0),
        FormulaKind::Unsupported(formula) => Err(SimError::UnsupportedFormula {
            tokugi_id: profile.id,
            formula,
        }),
    }
}

fn spend_mp_and_defend(
    state: &mut BattleState,
    actor_slot: u8,
    profile: &crate::rules::TokugiProfile,
    events: &mut EventBuffer,
) -> Result<bool, SimError> {
    let mp = state.slot(actor_slot)?.mp;
    if mp < profile.mp_cost {
        return Err(SimError::InsufficientMp {
            slot: actor_slot,
            required: profile.mp_cost,
            available: mp,
        });
    }
    state.slot_mut(actor_slot)?.mp = mp - profile.mp_cost;
    if profile.formula != FormulaKind::Defend {
        return Ok(false);
    }
    state
        .slot_mut(actor_slot)?
        .flags
        .set(CombatantFlags::GUARDING, true);
    events.push(BattleEvent {
        actor: actor_slot,
        target: actor_slot,
        tokugi_id: profile.id,
        outcome: ActionOutcome::Guarded,
        target_hp_after: state.slot(actor_slot)?.hp,
    })?;
    Ok(true)
}

pub fn resolve_action(
    state: &mut BattleState,
    action: SlotAction,
    rules: &BattleRules<'_>,
    events: &mut EventBuffer,
) -> Result<(), SimError> {
    validate_active_slot(state, action.actor)?;
    validate_active_slot(state, action.target)?;
    let tokugi_id = action.kind.tokugi_id();
    let profile = rules.tokugi_profile(tokugi_id)?;
    let actor = *state.slot(action.actor)?;
    if !actor.is_alive() {
        return events.push(BattleEvent {
            actor: action.actor,
            target: action.target,
            tokugi_id,
            outcome: ActionOutcome::SkippedDead,
            target_hp_after: state.slot(action.target)?.hp,
        });
    }
    if spend_mp_and_defend(state, action.actor, &profile, events)? {
        return Ok(());
    }
    let defender = *state.slot(action.target)?;
    let is_crit =
        action.critical && ((profile.flags & FLAG_CRIT_ALLOWED) != 0 || tokugi_id == 0x69);
    let raw = evaluate_formula(state, &actor, &defender, action, &profile, is_crit)?;
    let res = apply_resistance_and_guard(
        raw,
        &defender,
        &profile,
        state.mode,
        action.target,
        state.player_side_bit,
    );
    let (outcome, target_hp_after) = apply_hp_delta(state, action.target, res, is_crit)?;
    events.push(BattleEvent {
        actor: action.actor,
        target: action.target,
        tokugi_id,
        outcome,
        target_hp_after,
    })
}

pub fn end_turn(state: &mut BattleState) {
    for unit in &mut state.combatants {
        unit.flags.set(CombatantFlags::GUARDING, false);
    }
    state.turn = state.turn.wrapping_add(1);
}

pub fn resolve_turn(
    state: &mut BattleState,
    actions: &[SlotAction],
    rules: &BattleRules<'_>,
    events: &mut EventBuffer,
) -> Result<TurnSummary, SimError> {
    events.clear();
    let pre_digest = state.state_digest();
    let pre_draws = state.prng.draws;
    for &action in actions {
        resolve_action(state, action, rules, events)?;
    }
    end_turn(state);
    let post_digest = state.state_digest();
    Ok(TurnSummary {
        turn: state.turn,
        pre_digest,
        post_digest,
        prng_draws: state.prng.draws.wrapping_sub(pre_draws),
        events_written: events.as_slice().len(),
    })
}
