mod condition;
mod scene;

use playdqmj1_formats::tables::ai::{
    AI_PATTERN_RULES, AI_RULE_TERMINATOR, AI_SCORE_VETO, AiPatternRule, AiTables,
};

use crate::aim::{MAX_INSTINCT, wit};
use crate::effects::Effect;
use crate::engine::Engine;
use crate::error::SimError;
use crate::events::ActionKind;
use crate::gate::mp_cost;
use crate::report::{BattleLog, BattleOrder};
use crate::rules::{BattleRules, SKILL_ATTACK, SKILL_DEFEND};
use crate::spec::MAX_KNOWN_SKILLS;
use crate::state::{BattleState, MAX_SLOTS};
use crate::validate::{check_order, check_running, is_playable};
use condition::{Condition, Query};

const MAX_CANDIDATES: usize = MAX_KNOWN_SKILLS + 3;
const PLAIN_TACTIC: u8 = 3;
const VARIED_TACTIC: u8 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AiMind {
    pub tactic: u8,
    pub instinct: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AiScore {
    pub score: Option<i16>,
    pub missing_conditions: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AiChoice {
    pub order: BattleOrder,
    pub score: Option<i16>,
    pub missing_conditions: u16,
}

struct Judge<'a, 'r, 't> {
    engine: Engine<'a, 'r>,
    tables: &'a AiTables<'t>,
    slot: u8,
    tactic: u8,
    level: u8,
    intel: u8,
}

pub fn supports_ai_condition(condition_id: u16) -> bool {
    Condition::from_id(condition_id).is_some()
}

pub fn score_skill(
    state: &mut BattleState,
    slot: u8,
    mind: AiMind,
    skill_id: u8,
    tables: &AiTables<'_>,
    rules: &BattleRules<'_>,
) -> Result<AiScore, SimError> {
    let mut next = *state;
    let mut log = BattleLog::new();
    let score = Judge::new(&mut next, slot, mind, tables, rules, &mut log)?.score(skill_id)?;
    *state = next;
    Ok(score)
}

pub fn choose_skill(
    state: &mut BattleState,
    slot: u8,
    mind: AiMind,
    tables: &AiTables<'_>,
    rules: &BattleRules<'_>,
) -> Result<AiChoice, SimError> {
    let mut next = *state;
    let mut log = BattleLog::new();
    let mut judge = Judge::new(&mut next, slot, mind, tables, rules, &mut log)?;
    if judge.engine.uses_enemy_column(slot) {
        return Err(SimError::ScriptedFighter { slot });
    }
    let choice = judge.choose()?;
    check_order(&next, choice.order, rules)?;
    *state = next;
    Ok(choice)
}

pub fn choose_target(
    state: &mut BattleState,
    slot: u8,
    skill_id: u8,
    rules: &BattleRules<'_>,
) -> Result<u8, SimError> {
    check_running(state)?;
    if !state.occupied(slot)?.is_up() {
        return Err(SimError::FallenActor { slot });
    }
    let mut next = *state;
    let mut log = BattleLog::new();
    let mut engine = Engine {
        state: &mut next,
        rules,
        log: &mut log,
        chosen: [SKILL_ATTACK; MAX_SLOTS],
    };
    let skill = engine.skill_of(slot, skill_id)?;
    let target = engine.pick_target(slot, &skill)?;
    *state = next;
    Ok(target)
}

impl<'a, 'r, 't> Judge<'a, 'r, 't> {
    fn new(
        state: &'a mut BattleState,
        slot: u8,
        mind: AiMind,
        tables: &'a AiTables<'t>,
        rules: &'a BattleRules<'r>,
        log: &'a mut BattleLog,
    ) -> Result<Self, SimError> {
        check_running(state)?;
        if !state.occupied(slot)?.is_up() {
            return Err(SimError::FallenActor { slot });
        }
        if mind.tactic > PLAIN_TACTIC || mind.instinct > MAX_INSTINCT {
            return Err(SimError::InvalidMind { slot });
        }
        let engine = Engine {
            state,
            rules,
            log,
            chosen: [SKILL_ATTACK; MAX_SLOTS],
        };
        let (level, intel) = if engine.uses_enemy_column(slot) {
            (mind.instinct, mind.instinct * 2)
        } else {
            let level = wit(engine.fighter(slot).base.wisdom);
            (level, level)
        };
        Ok(Self {
            engine,
            tables,
            slot,
            tactic: mind.tactic,
            level,
            intel,
        })
    }

    fn score(&mut self, skill_id: u8) -> Result<AiScore, SimError> {
        let missing = SimError::MissingCatalog { name: "AiTables" };
        let mut total = AiScore {
            score: None,
            missing_conditions: 0,
        };
        let mut score = self
            .tables
            .tactic_correction(skill_id, self.tactic)
            .ok_or(missing)?;
        let class = self
            .tables
            .action_class(usize::from(skill_id))
            .ok_or(missing)?;
        let repeated = self.engine.fighter(self.slot).last_skill == Some(skill_id);
        if self.tactic == VARIED_TACTIC && repeated && skill_id != SKILL_ATTACK {
            return Ok(total);
        }
        let query = Query {
            slot: self.slot,
            skill: self.engine.rules.skill(skill_id)?,
            tactic: self.tactic,
            careless: self.level == 0,
        };
        for index in 0..AI_PATTERN_RULES {
            let rule = self.tables.pattern_rule(class, index).ok_or(missing)?;
            if rule.condition_id == AI_RULE_TERMINATOR {
                break;
            }
            if !self.tables.intel_allows(rule.condition_id, self.intel) {
                continue;
            }
            let Some(condition) = Condition::from_id(rule.condition_id) else {
                total.missing_conditions += 1;
                continue;
            };
            let delta = self.weigh(rule, condition, &query)?;
            if delta == AI_SCORE_VETO {
                return Ok(total);
            }
            score = score.wrapping_add(delta);
        }
        total.score = Some(score);
        Ok(total)
    }

    fn weigh(
        &mut self,
        rule: AiPatternRule,
        condition: Condition,
        query: &Query,
    ) -> Result<i16, SimError> {
        let holds = self.engine.meets(condition, query)?;
        Ok(match (condition, holds) {
            (Condition::Bargain, true) => self.bargain(query),
            (Condition::Bargain, false) => 0,
            (_, true) => rule.score_if_true,
            (_, false) => rule.score_if_false,
        })
    }

    fn bargain(&self, query: &Query) -> i16 {
        let cost = mp_cost(self.engine.fighter(self.slot), &query.skill);
        let gain = 50i32.checked_div(cost).unwrap_or(50) + 50 - cost * 2;
        i16::try_from(gain.max(0)).unwrap_or(i16::MAX)
    }

    fn choose(&mut self) -> Result<AiChoice, SimError> {
        let fighter = self.engine.fighter(self.slot);
        if fighter.has(Effect::PreparedRevival) || fighter.has(Effect::PreparedHealing) {
            let foes = self.engine.foes_of(self.slot);
            let target = foes.iter().next().unwrap_or(self.slot);
            return Ok(self.settle(SKILL_ATTACK, target, None, 0));
        }
        if self.tactic == PLAIN_TACTIC {
            let skill_id = self.strike_or_defend(1)?;
            return self.aim(skill_id, None, 0);
        }
        let mut ranked = [(SKILL_ATTACK, AI_SCORE_VETO); MAX_CANDIDATES];
        let mut missing_conditions = 0u16;
        let skills = self.engine.fighter(self.slot).skills;
        let learned = self.engine.fighter(self.slot).learned_skill();
        let known = skills.as_slice().iter().copied().chain(learned);
        for (entry, skill_id) in ranked
            .iter_mut()
            .zip(core::iter::once(SKILL_ATTACK).chain(known))
        {
            if !is_playable(self.engine.state, skill_id, self.engine.rules) {
                continue;
            }
            let judged = self.score(skill_id)?;
            missing_conditions = missing_conditions.saturating_add(judged.missing_conditions);
            *entry = (skill_id, judged.score.unwrap_or(AI_SCORE_VETO));
        }
        self.rank(&mut ranked);
        let (skill_id, score) = ranked[0];
        let score = (score >= 0).then_some(score);
        let skill_id = match score {
            Some(_) => skill_id,
            None => self.strike_or_defend(2)?,
        };
        self.aim(skill_id, score, missing_conditions)
    }

    fn strike_or_defend(&mut self, doubts: u8) -> Result<u8, SimError> {
        if self.level == 0 {
            return Ok(SKILL_ATTACK);
        }
        for _ in 0..doubts {
            if self.engine.should_strike(self.slot)? {
                return Ok(SKILL_ATTACK);
            }
        }
        Ok(SKILL_DEFEND)
    }

    fn aim(
        &mut self,
        skill_id: u8,
        score: Option<i16>,
        missing_conditions: u16,
    ) -> Result<AiChoice, SimError> {
        let skill = self.engine.skill_of(self.slot, skill_id)?;
        let target = self.engine.pick_target(self.slot, &skill)?;
        Ok(self.settle(skill_id, target, score, missing_conditions))
    }

    const fn settle(
        &self,
        skill_id: u8,
        target: u8,
        score: Option<i16>,
        missing_conditions: u16,
    ) -> AiChoice {
        AiChoice {
            order: BattleOrder {
                actor: self.slot,
                target,
                kind: ActionKind::from_skill(skill_id),
            },
            score,
            missing_conditions,
        }
    }

    fn rank(&mut self, ranked: &mut [(u8, i16); MAX_CANDIDATES]) {
        for first in 0..MAX_CANDIDATES {
            for second in first..MAX_CANDIDATES {
                let (held, rival) = (ranked[first].1, ranked[second].1);
                if held < rival || (held == rival && self.engine.draw() & 1 == 1) {
                    ranked.swap(first, second);
                }
            }
        }
    }
}
