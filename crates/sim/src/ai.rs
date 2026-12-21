use playdqmj1_formats::tables::ai::{
    AI_PATTERN_RULES, AI_RULE_TERMINATOR, AI_SCORE_VETO, AiTables,
};

use crate::prng::BattlePrng;
use crate::rules::BattleRules;
use crate::state::{BattleState, Combatant, StatusFlags};

pub const MAX_AI_CANDIDATES: usize = 33;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AiCandidate {
    pub tokugi_id: u8,
    pub target: u8,
    pub score: i16,
}

fn eval_ai_condition(
    cond_id: u16,
    state: &BattleState,
    actor: &Combatant,
    target: &Combatant,
    tokugi_id: u8,
    rules: &BattleRules<'_>,
) -> bool {
    match cond_id {
        0 => !target.is_alive(),
        1 => u32::from(target.hp) * 2 <= u32::from(target.max_hp),
        2 => u32::from(target.hp) * 4 <= u32::from(target.max_hp),
        3 => u32::from(actor.hp) * 2 <= u32::from(actor.max_hp),
        4 => u32::from(actor.hp) * 4 <= u32::from(actor.max_hp),
        5 => target.is_guarding(),
        6 => actor.tension_stage >= 4,
        7 => target
            .status
            .contains(StatusFlags::POISON | StatusFlags::ENVENOM),
        8 => target
            .status
            .contains(StatusFlags::SLEEP | StatusFlags::PARALYSIS),
        9 => target.stat_stages.attack >= 2,
        10 => target.stat_stages.defense <= -2,
        11 => rules
            .tokugi_profile(tokugi_id)
            .is_ok_and(|p| actor.mp < p.mp_cost),
        12 => rules
            .tokugi_profile(tokugi_id)
            .is_ok_and(|p| target.resistance_at(p.element) == 5),
        13 => state.turn == 0,
        _ => false,
    }
}

pub fn score_ai_candidate(
    ai: &AiTables<'_>,
    rules: &BattleRules<'_>,
    state: &BattleState,
    actor_slot: u8,
    target_slot: u8,
    tokugi_id: u8,
) -> i16 {
    let (Ok(actor), Ok(target)) = (state.slot(actor_slot), state.slot(target_slot)) else {
        return AI_SCORE_VETO;
    };
    if !actor.is_alive() || !target.is_alive() {
        return AI_SCORE_VETO;
    }
    if let Ok(profile) = rules.tokugi_profile(tokugi_id)
        && actor.mp < profile.mp_cost
    {
        return AI_SCORE_VETO;
    }
    let mut score = ai
        .tactic_correction(tokugi_id, actor.ai_tactic)
        .unwrap_or(0);
    let Some(class_id) = ai.action_class(usize::from(tokugi_id)) else {
        return score;
    };
    for rule_idx in 0..AI_PATTERN_RULES {
        let Some(rule) = ai.pattern_rule(class_id, rule_idx) else {
            break;
        };
        if rule.condition_id == AI_RULE_TERMINATOR {
            break;
        }
        if !ai.intel_allows(rule.condition_id, actor.ai_intel) {
            continue;
        }
        let cond = eval_ai_condition(rule.condition_id, state, actor, target, tokugi_id, rules);
        let delta = if cond {
            rule.score_if_true
        } else {
            rule.score_if_false
        };
        if delta == AI_SCORE_VETO {
            return AI_SCORE_VETO;
        }
        score = score.saturating_add(delta);
    }
    score
}

pub fn select_ai_action(
    ai: &AiTables<'_>,
    rules: &BattleRules<'_>,
    state: &BattleState,
    actor_slot: u8,
    candidates: &mut [AiCandidate],
    prng: &mut BattlePrng,
) -> Option<AiCandidate> {
    let limit = candidates.len().min(MAX_AI_CANDIDATES);
    if limit == 0 {
        return None;
    }
    for cand in &mut candidates[..limit] {
        cand.score = score_ai_candidate(ai, rules, state, actor_slot, cand.target, cand.tokugi_id);
    }
    let synced = state.mode.uses_synced_prng();
    let mut best = candidates[0];
    for &cand in &candidates[1..limit] {
        let take = match cand.score.cmp(&best.score) {
            core::cmp::Ordering::Greater => true,
            core::cmp::Ordering::Equal => (prng.next_u32(synced) & 1) != 0,
            core::cmp::Ordering::Less => false,
        };
        if take {
            best = cand;
        }
    }
    if best.score == AI_SCORE_VETO {
        None
    } else {
        Some(best)
    }
}
