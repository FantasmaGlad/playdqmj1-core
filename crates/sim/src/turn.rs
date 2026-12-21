use crate::damage::{
    ResistanceOutcome, apply_resistance_and_guard, eval_critical_base, eval_physical_base,
    eval_spell_base,
};
use crate::error::SimError;
pub use crate::events::{
    ActionKind, ActionOutcome, BattleEvent, EventBuffer, MAX_TURN_EVENTS, SlotAction, TurnSummary,
};
use crate::initiative::{InitiativeEntry, compute_initiative_score, sort_turn_order};
use crate::item::resolve_battle_item;
use crate::rules::{BattleRules, FLAG_CRIT_ALLOWED, FormulaKind, TOKUGI_NORMAL_ATTACK};
use crate::state::{BattleState, CombatantFlags, MAX_SLOTS, StatKind, StatusFlags};
use crate::status::{
    PreActionGate, apply_stat_stage_delta, apply_status_cure, check_pre_action_status,
    poison_tick_damage, roll_critical_ready, roll_evasion,
};

fn validate_active_slot(state: &BattleState, slot: u8) -> Result<(), SimError> {
    if !state.slot(slot)?.is_active() {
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
                if target.status.contains(StatusFlags::SLEEP) {
                    target.status.set(StatusFlags::SLEEP, false);
                    target.status_turns[0] = 0;
                }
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
        ResistanceOutcome::Bounced(raw) => Ok((
            ActionOutcome::Bounced {
                amount: u16::try_from(raw).unwrap_or(0),
            },
            target.hp,
        )),
        ResistanceOutcome::Immune => Ok((ActionOutcome::Immune, target.hp)),
    }
}

fn evaluate_damage_formula(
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
        FormulaKind::Unsupported(formula) => Err(SimError::UnsupportedFormula {
            tokugi_id: profile.id,
            formula,
        }),
        _ => Ok(0),
    }
}

fn apply_support_formula(
    state: &mut BattleState,
    action: SlotAction,
    formula: FormulaKind,
) -> Result<Option<(u8, ActionOutcome)>, SimError> {
    match formula {
        FormulaKind::Defend => {
            state
                .slot_mut(action.actor)?
                .flags
                .set(CombatantFlags::GUARDING, true);
            Ok(Some((action.actor, ActionOutcome::Guarded)))
        }
        FormulaKind::PsycheUp => {
            let unit = state.slot_mut(action.actor)?;
            let next = unit.tension_stage.saturating_add(1).min(4);
            unit.tension_stage = next;
            Ok(Some((
                action.actor,
                ActionOutcome::TensionUp { stage: next },
            )))
        }
        FormulaKind::CurePoison => {
            let _ = apply_status_cure(
                state.slot_mut(action.target)?,
                StatusFlags::POISON | StatusFlags::ENVENOM,
            );
            Ok(Some((action.target, ActionOutcome::CuredStatus)))
        }
        FormulaKind::CureParalysisSleep => {
            let _ = apply_status_cure(
                state.slot_mut(action.target)?,
                StatusFlags::PARALYSIS | StatusFlags::SLEEP,
            );
            Ok(Some((action.target, ActionOutcome::CuredStatus)))
        }
        FormulaKind::BuffAttack => {
            let new_tier =
                apply_stat_stage_delta(state.slot_mut(action.target)?, StatKind::Attack, 2);
            Ok(Some((
                action.target,
                ActionOutcome::StatChanged {
                    stat: StatKind::Attack,
                    stage: new_tier,
                },
            )))
        }
        _ => Ok(None),
    }
}

fn spend_mp(state: &mut BattleState, actor_slot: u8, mp_cost: u16) -> Result<(), SimError> {
    let mp = state.slot(actor_slot)?.mp;
    if mp < mp_cost {
        return Err(SimError::InsufficientMp {
            slot: actor_slot,
            required: mp_cost,
            available: mp,
        });
    }
    state.slot_mut(actor_slot)?.mp = mp - mp_cost;
    Ok(())
}

fn resolve_damage_action(
    state: &mut BattleState,
    action: SlotAction,
    profile: &crate::rules::TokugiProfile,
    events: &mut EventBuffer,
) -> Result<(), SimError> {
    let actor = *state.slot(action.actor)?;
    let defender = *state.slot(action.target)?;
    let is_crit =
        action.critical && ((profile.flags & FLAG_CRIT_ALLOWED) != 0 || profile.id == 0x69);
    let raw = evaluate_damage_formula(state, &actor, &defender, action, profile, is_crit)?;
    let res = apply_resistance_and_guard(
        raw,
        &defender,
        profile,
        state.mode,
        action.target,
        state.player_side_bit,
    );
    let (outcome, target_hp_after) = apply_hp_delta(state, action.target, res, is_crit)?;
    if actor.tension_stage > 0 {
        state.slot_mut(action.actor)?.tension_stage = 0;
    }
    events.push(BattleEvent {
        actor: action.actor,
        target: action.target,
        tokugi_id: profile.id,
        outcome,
        target_hp_after,
    })
}

pub fn resolve_action(
    state: &mut BattleState,
    action: SlotAction,
    rules: &BattleRules<'_>,
    events: &mut EventBuffer,
) -> Result<(), SimError> {
    validate_active_slot(state, action.actor)?;
    validate_active_slot(state, action.target)?;
    if !state.slot(action.actor)?.is_alive() {
        return events.push(BattleEvent {
            actor: action.actor,
            target: action.target,
            tokugi_id: action.kind.tokugi_id(),
            outcome: ActionOutcome::SkippedDead,
            target_hp_after: state.slot(action.target)?.hp,
        });
    }
    if let ActionKind::Item(item_id) = action.kind {
        return resolve_battle_item(state, action.actor, action.target, item_id, rules, events);
    }
    let profile = rules.tokugi_profile(action.kind.tokugi_id())?;
    spend_mp(state, action.actor, profile.mp_cost)?;
    if let Some((target_slot, outcome)) = apply_support_formula(state, action, profile.formula)? {
        return events.push(BattleEvent {
            actor: action.actor,
            target: target_slot,
            tokugi_id: profile.id,
            outcome,
            target_hp_after: state.slot(target_slot)?.hp,
        });
    }
    resolve_damage_action(state, action, &profile, events)
}

pub fn end_turn(state: &mut BattleState) {
    for unit in &mut state.combatants {
        unit.flags.set(CombatantFlags::GUARDING, false);
    }
    state.turn = state.turn.wrapping_add(1);
}

pub fn tick_end_of_turn(state: &mut BattleState, events: &mut EventBuffer) -> Result<(), SimError> {
    for (idx, unit) in state.combatants.iter_mut().enumerate() {
        let slot = u8::try_from(idx).unwrap_or(0);
        let dmg = poison_tick_damage(unit);
        if dmg > 0 {
            unit.hp = unit.hp.saturating_sub(dmg);
            let hp_after = unit.hp;
            events.push(BattleEvent {
                actor: slot,
                target: slot,
                tokugi_id: 0,
                outcome: ActionOutcome::PoisonTick { amount: dmg },
                target_hp_after: hp_after,
            })?;
        }
    }
    end_turn(state);
    Ok(())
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
    Ok(TurnSummary {
        turn: state.turn,
        pre_digest,
        post_digest: state.state_digest(),
        prng_draws: state.prng.draws.wrapping_sub(pre_draws),
        events_written: events.as_slice().len(),
    })
}

fn execute_gated_action(
    state: &mut BattleState,
    mut action: SlotAction,
    rules: &BattleRules<'_>,
    events: &mut EventBuffer,
) -> Result<(), SimError> {
    validate_active_slot(state, action.actor)?;
    validate_active_slot(state, action.target)?;
    if !state.slot(action.actor)?.is_alive() {
        return resolve_action(state, action, rules, events);
    }
    match check_pre_action_status(state, action.actor)? {
        PreActionGate::Blocked => {
            return events.push(BattleEvent {
                actor: action.actor,
                target: action.target,
                tokugi_id: action.kind.tokugi_id(),
                outcome: ActionOutcome::StatusBlocked,
                target_hp_after: state.slot(action.target)?.hp,
            });
        }
        PreActionGate::ConfusedTarget(new_tgt) => action.target = new_tgt,
        PreActionGate::Proceed => {}
    }
    let synced = state.mode.uses_synced_prng();
    if matches!(action.kind, ActionKind::Attack) {
        let actor = *state.slot(action.actor)?;
        let defender = *state.slot(action.target)?;
        if !action.critical {
            action.critical = roll_critical_ready(actor.crit_denom, &mut state.prng, synced);
        }
        if roll_evasion(&actor, &defender, &mut state.prng, synced) {
            return events.push(BattleEvent {
                actor: action.actor,
                target: action.target,
                tokugi_id: TOKUGI_NORMAL_ATTACK,
                outcome: ActionOutcome::Evaded,
                target_hp_after: defender.hp,
            });
        }
    }
    resolve_action(state, action, rules, events)
}

pub fn resolve_ordered_turn(
    state: &mut BattleState,
    actions: &[SlotAction],
    rules: &BattleRules<'_>,
    events: &mut EventBuffer,
) -> Result<TurnSummary, SimError> {
    events.clear();
    let pre_digest = state.state_digest();
    let pre_draws = state.prng.draws;
    let synced = state.mode.uses_synced_prng();
    let count = actions.len().min(MAX_SLOTS);
    let mut order = [InitiativeEntry::default(); MAX_SLOTS];
    for i in 0..count {
        let act = actions[i];
        let unit = *state.slot(act.actor)?;
        let flags = rules
            .tokugi_profile(act.kind.tokugi_id())
            .map_or(0, |p| p.flags);
        let score = compute_initiative_score(
            act.actor,
            &unit,
            act.kind.tokugi_id(),
            flags,
            &mut state.prng,
            synced,
        );
        order[i] = InitiativeEntry {
            slot: u8::try_from(i).unwrap_or(0),
            tokugi_id: act.kind.tokugi_id(),
            score,
        };
    }
    sort_turn_order(&mut order[..count], &mut state.prng, synced);
    for entry in &order[..count] {
        execute_gated_action(state, actions[usize::from(entry.slot)], rules, events)?;
    }
    tick_end_of_turn(state, events)?;
    Ok(TurnSummary {
        turn: state.turn,
        pre_digest,
        post_digest: state.state_digest(),
        prng_draws: state.prng.draws.wrapping_sub(pre_draws),
        events_written: events.as_slice().len(),
    })
}
