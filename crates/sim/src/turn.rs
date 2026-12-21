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
use crate::rules::{
    BattleRules, FLAG_CRIT_ALLOWED, FormulaKind, TOKUGI_NORMAL_ATTACK, TokugiProfile,
};
use crate::state::{BattleState, CombatantFlags, MAX_SLOTS, StatKind, StatusFlags};
use crate::status::{
    PreActionGate, apply_stat_stage_delta, apply_status_cure, check_pre_action_status,
    poison_tick_damage, roll_critical_ready, roll_evasion,
};
use crate::transaction::commit_on_success;
use crate::validate::{mp_after_cost, require_active_slot, require_distinct_actors};

fn apply_hp_delta(
    state: &mut BattleState,
    slot: u8,
    outcome: ResistanceOutcome,
    critical: bool,
) -> Result<ActionOutcome, SimError> {
    let target = state.slot_mut(slot)?;
    match outcome {
        ResistanceOutcome::Damage(raw) => {
            let amount = u16::try_from(raw).unwrap_or(0);
            target.hp = target.hp.saturating_sub(amount);
            if amount > 0 {
                target.flags.set(CombatantFlags::WAKE_ON_DAMAGE, false);
                if target.status.contains(StatusFlags::SLEEP) {
                    target.status.set(StatusFlags::SLEEP, false);
                    target.status_turns[0] = 0;
                }
            }
            Ok(if critical {
                ActionOutcome::CriticalDamage { amount }
            } else {
                ActionOutcome::HitDamage { amount }
            })
        }
        ResistanceOutcome::Absorbed(raw) => {
            let amount = u16::try_from(raw).unwrap_or(0);
            target.hp = target.hp.saturating_add(amount).min(target.max_hp);
            Ok(ActionOutcome::Absorbed { amount })
        }
        ResistanceOutcome::Bounced(raw) => Ok(ActionOutcome::Bounced {
            amount: u16::try_from(raw).unwrap_or(0),
        }),
        ResistanceOutcome::Immune => Ok(ActionOutcome::Immune),
    }
}

fn apply_damage(
    state: &mut BattleState,
    action: SlotAction,
    profile: &TokugiProfile,
) -> Result<ActionOutcome, SimError> {
    let actor = *state.slot(action.actor)?;
    let defender = *state.slot(action.target)?;
    let mode = state.mode;
    let enemy_bit = state.enemy_side_bit;
    let prng = &mut state.prng;
    let physical = profile.formula == FormulaKind::Physical;
    let critical =
        action.critical && ((profile.flags & FLAG_CRIT_ALLOWED) != 0 || profile.id == 0x69);
    let raw = if physical && critical {
        eval_critical_base(
            &actor,
            &defender,
            profile,
            mode,
            action.actor,
            enemy_bit,
            prng,
        )
    } else if physical {
        eval_physical_base(&actor, &defender, profile, mode, action.actor, prng)
    } else {
        eval_spell_base(
            &actor,
            &defender,
            profile,
            mode,
            action.actor,
            enemy_bit,
            prng,
        )
    };
    let resisted = apply_resistance_and_guard(
        raw,
        &defender,
        profile,
        mode,
        action.target,
        state.player_side_bit,
    );
    let outcome = apply_hp_delta(state, action.target, resisted, critical)?;
    state.slot_mut(action.actor)?.tension_stage = 0;
    Ok(outcome)
}

fn apply_formula(
    state: &mut BattleState,
    action: SlotAction,
    profile: &TokugiProfile,
) -> Result<(u8, ActionOutcome), SimError> {
    let SlotAction { actor, target, .. } = action;
    match profile.formula {
        FormulaKind::Physical | FormulaKind::Spell => {
            Ok((target, apply_damage(state, action, profile)?))
        }
        FormulaKind::Defend => {
            let unit = state.slot_mut(actor)?;
            unit.flags.set(CombatantFlags::GUARDING, true);
            Ok((actor, ActionOutcome::Guarded))
        }
        FormulaKind::PsycheUp => {
            let unit = state.slot_mut(actor)?;
            let tier = unit.tension_stage.saturating_add(1).min(4);
            unit.tension_stage = tier;
            Ok((actor, ActionOutcome::TensionUp { stage: tier }))
        }
        FormulaKind::CurePoison => {
            let cured = StatusFlags::POISON | StatusFlags::ENVENOM;
            apply_status_cure(state.slot_mut(target)?, cured);
            Ok((target, ActionOutcome::CuredStatus))
        }
        FormulaKind::CureParalysisSleep => {
            let cured = StatusFlags::PARALYSIS | StatusFlags::SLEEP;
            apply_status_cure(state.slot_mut(target)?, cured);
            Ok((target, ActionOutcome::CuredStatus))
        }
        FormulaKind::BuffAttack => {
            let stat = StatKind::Attack;
            let tier = apply_stat_stage_delta(state.slot_mut(target)?, stat, 2);
            Ok((target, ActionOutcome::StatChanged { stat, stage: tier }))
        }
        FormulaKind::Unsupported(formula) => Err(SimError::UnsupportedFormula {
            tokugi_id: profile.id,
            formula,
        }),
    }
}

pub fn resolve_action(
    state: &mut BattleState,
    action: SlotAction,
    rules: &BattleRules<'_>,
    events: &mut EventBuffer,
) -> Result<(), SimError> {
    commit_on_success(state, events, |next, recorded| {
        execute_action(next, action, rules, recorded)
    })
}

fn execute_action(
    state: &mut BattleState,
    action: SlotAction,
    rules: &BattleRules<'_>,
    events: &mut EventBuffer,
) -> Result<(), SimError> {
    require_active_slot(state, action.actor)?;
    require_active_slot(state, action.target)?;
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
    let profile = rules.supported_tokugi(action.kind.tokugi_id())?;
    let remaining_mp = mp_after_cost(state, action.actor, profile.mp_cost)?;
    state.slot_mut(action.actor)?.mp = remaining_mp;
    let (target, outcome) = apply_formula(state, action, &profile)?;
    events.push(BattleEvent {
        actor: action.actor,
        target,
        tokugi_id: profile.id,
        outcome,
        target_hp_after: state.slot(target)?.hp,
    })
}

pub fn end_turn(state: &mut BattleState) {
    for unit in &mut state.combatants {
        unit.flags.set(CombatantFlags::GUARDING, false);
    }
    state.turn = state.turn.wrapping_add(1);
}

pub fn tick_end_of_turn(state: &mut BattleState, events: &mut EventBuffer) -> Result<(), SimError> {
    commit_on_success(state, events, apply_end_of_turn)
}

fn apply_end_of_turn(state: &mut BattleState, events: &mut EventBuffer) -> Result<(), SimError> {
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

fn execute_gated_action(
    state: &mut BattleState,
    mut action: SlotAction,
    rules: &BattleRules<'_>,
    events: &mut EventBuffer,
) -> Result<(), SimError> {
    require_active_slot(state, action.actor)?;
    require_active_slot(state, action.target)?;
    if !state.slot(action.actor)?.is_alive() {
        return execute_action(state, action, rules, events);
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
    execute_action(state, action, rules, events)
}

fn roll_turn_order(
    state: &mut BattleState,
    actions: &[SlotAction],
    rules: &BattleRules<'_>,
) -> Result<([InitiativeEntry; MAX_SLOTS], usize), SimError> {
    require_distinct_actors(actions)?;
    let synced = state.mode.uses_synced_prng();
    let count = actions.len();
    let mut order = [InitiativeEntry::default(); MAX_SLOTS];
    for (idx, (entry, action)) in order.iter_mut().zip(actions).enumerate() {
        let unit = *state.slot(action.actor)?;
        let tokugi_id = action.kind.tokugi_id();
        let flags = rules.tokugi_profile(tokugi_id).map_or(0, |p| p.flags);
        *entry = InitiativeEntry {
            action_index: u8::try_from(idx).unwrap_or(0),
            tokugi_id,
            score: compute_initiative_score(
                action.actor,
                &unit,
                tokugi_id,
                flags,
                &mut state.prng,
                synced,
            ),
        };
    }
    sort_turn_order(&mut order[..count], &mut state.prng, synced);
    Ok((order, count))
}

pub fn resolve_ordered_turn(
    state: &mut BattleState,
    actions: &[SlotAction],
    rules: &BattleRules<'_>,
    events: &mut EventBuffer,
) -> Result<TurnSummary, SimError> {
    commit_on_success(state, events, |next, recorded| {
        run_turn(next, actions, rules, recorded)
    })
}

fn run_turn(
    state: &mut BattleState,
    actions: &[SlotAction],
    rules: &BattleRules<'_>,
    events: &mut EventBuffer,
) -> Result<TurnSummary, SimError> {
    events.clear();
    let pre_digest = state.state_digest();
    let pre_draws = state.prng.draws;
    let (order, count) = roll_turn_order(state, actions, rules)?;
    for entry in &order[..count] {
        execute_gated_action(
            state,
            actions[usize::from(entry.action_index)],
            rules,
            events,
        )?;
    }
    apply_end_of_turn(state, events)?;
    Ok(TurnSummary {
        turn: state.turn,
        pre_digest,
        post_digest: state.state_digest(),
        prng_draws: state.prng.draws.wrapping_sub(pre_draws),
        events_written: events.as_slice().len(),
    })
}
