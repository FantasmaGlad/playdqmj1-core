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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AiScore {
    pub score: i16,
    pub unknown_conditions: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AiSelection {
    pub action: Option<AiCandidate>,
    pub unknown_conditions: u16,
}

fn eval_ai_condition(
    cond_id: u16,
    state: &BattleState,
    actor: &Combatant,
    target: &Combatant,
    tokugi_id: u8,
    rules: &BattleRules<'_>,
) -> Option<bool> {
    let holds = match cond_id {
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
        _ => return None,
    };
    Some(holds)
}

fn score_pattern(
    ai: &AiTables<'_>,
    rules: &BattleRules<'_>,
    state: &BattleState,
    actor: &Combatant,
    target: &Combatant,
    tokugi_id: u8,
    base: i16,
) -> AiScore {
    let mut total = AiScore {
        score: base,
        unknown_conditions: 0,
    };
    let Some(class_id) = ai.action_class(usize::from(tokugi_id)) else {
        return total;
    };
    let pattern = (0..AI_PATTERN_RULES)
        .map_while(|idx| ai.pattern_rule(class_id, idx))
        .take_while(|rule| rule.condition_id != AI_RULE_TERMINATOR)
        .filter(|rule| ai.intel_allows(rule.condition_id, actor.ai_intel));
    for rule in pattern {
        let holds = eval_ai_condition(rule.condition_id, state, actor, target, tokugi_id, rules);
        let delta = match holds {
            Some(true) => rule.score_if_true,
            Some(false) => rule.score_if_false,
            None => {
                total.unknown_conditions += 1;
                continue;
            }
        };
        if delta == AI_SCORE_VETO {
            total.score = AI_SCORE_VETO;
            break;
        }
        total.score = total.score.saturating_add(delta);
    }
    total
}

pub fn score_ai_candidate(
    ai: &AiTables<'_>,
    rules: &BattleRules<'_>,
    state: &BattleState,
    actor_slot: u8,
    target_slot: u8,
    tokugi_id: u8,
) -> AiScore {
    let vetoed = AiScore {
        score: AI_SCORE_VETO,
        unknown_conditions: 0,
    };
    let (Ok(actor), Ok(target)) = (state.slot(actor_slot), state.slot(target_slot)) else {
        return vetoed;
    };
    if !actor.is_alive() || !target.is_alive() {
        return vetoed;
    }
    if let Ok(profile) = rules.tokugi_profile(tokugi_id)
        && actor.mp < profile.mp_cost
    {
        return vetoed;
    }
    let base = ai
        .tactic_correction(tokugi_id, actor.ai_tactic)
        .unwrap_or(0);
    score_pattern(ai, rules, state, actor, target, tokugi_id, base)
}

pub fn select_ai_action(
    ai: &AiTables<'_>,
    rules: &BattleRules<'_>,
    state: &BattleState,
    actor_slot: u8,
    candidates: &mut [AiCandidate],
    prng: &mut BattlePrng,
) -> AiSelection {
    let limit = candidates.len().min(MAX_AI_CANDIDATES);
    let mut selection = AiSelection::default();
    if limit == 0 {
        return selection;
    }
    for cand in &mut candidates[..limit] {
        let rated = score_ai_candidate(ai, rules, state, actor_slot, cand.target, cand.tokugi_id);
        cand.score = rated.score;
        selection.unknown_conditions += rated.unknown_conditions;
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
    selection.action = (best.score != AI_SCORE_VETO).then_some(best);
    selection
}
