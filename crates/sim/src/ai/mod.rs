mod condition;
mod fact;
mod rulebook;
mod scene;
mod script;

use playdqmj1_formats::tables::ai::{
    AI_PATTERN_RULES, AI_RULE_TERMINATOR, AI_SCORE_VETO, AiPatternRule, AiTables,
};

use crate::aim::wit;
use crate::engine::Engine;
use crate::error::SimError;
use crate::events::ActionKind;
use crate::gate::mp_cost;
use crate::report::{BattleLog, BattleOrder};
use crate::rules::{BattleRules, SKILL_ATTACK, SKILL_DEFEND, SKILL_PSYCHE_UP};
use crate::skill::Skill;
use crate::spec::{MAX_KNOWN_SKILLS, Traits};
use crate::state::{BattleState, MAX_SLOTS};
use crate::validate::{check_order, check_running, is_playable};
use condition::{Condition, Query};

pub(crate) use script::Scripted;
pub use script::{FoeScript, SCRIPT_ACTIONS, SCRIPT_PATTERNS};

const MAX_CANDIDATES: usize = MAX_KNOWN_SKILLS + 3;
const PLAIN_TACTIC: u8 = 3;
const VARIED_TACTIC: u8 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AiMind {
    pub tactic: u8,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TurnMinds<'t> {
    pub tables: AiTables<'t>,
    pub minds: [Option<AiMind>; MAX_SLOTS],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Moment {
    Planning,
    Acting,
}

struct Judge<'e, 'a, 'r> {
    engine: &'e mut Engine<'a, 'r>,
    tables: &'e AiTables<'e>,
    slot: u8,
    tactic: u8,
    level: u8,
    intel: u8,
    moment: Moment,
}

pub fn supports_ai_condition(condition_id: u16) -> bool {
    rulebook::find(condition_id).is_some()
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
    check_thinker(&next, slot)?;
    let mut log = BattleLog::new();
    let mut engine = Engine::new(&mut next, rules, &mut log);
    let score = Judge::new(&mut engine, slot, mind, tables, Moment::Planning)?.score(skill_id)?;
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
    check_thinker(&next, slot)?;
    let mut log = BattleLog::new();
    let mut engine = Engine::new(&mut next, rules, &mut log);
    let choice = Judge::new(&mut engine, slot, mind, tables, Moment::Planning)?.choose()?;
    check_order(&next, choice.order, rules)?;
    *state = next;
    Ok(choice)
}

fn check_thinker(state: &BattleState, slot: u8) -> Result<(), SimError> {
    check_running(state)?;
    if state.occupied(slot)?.is_up() {
        Ok(())
    } else {
        Err(SimError::FallenActor { slot })
    }
}

pub fn choose_target(
    state: &mut BattleState,
    slot: u8,
    skill_id: u8,
    rules: &BattleRules<'_>,
) -> Result<u8, SimError> {
    check_thinker(state, slot)?;
    let mut next = *state;
    let mut log = BattleLog::new();
    let mut engine = Engine::new(&mut next, rules, &mut log);
    let skill = engine.skill_of(slot, skill_id)?;
    let target = engine.pick_target(slot, &skill)?;
    *state = next;
    Ok(target)
}

impl Engine<'_, '_> {
    pub(crate) fn plan_for(&mut self, slot: u8) -> Result<Option<BattleOrder>, SimError> {
        let Some((tables, mind)) = self.mind_of(slot).filter(|_| self.is_up(slot)) else {
            return Ok(None);
        };
        let choice = Judge::new(self, slot, mind, tables, Moment::Planning)?.choose()?;
        Ok(Some(choice.order))
    }

    pub(crate) fn think_again(&mut self, slot: u8) -> Result<Option<(Skill, u8)>, SimError> {
        let Some((tables, mind)) = self.mind_of(slot) else {
            return Ok(None);
        };
        let released = self.released_skill(slot);
        let skill_id = match released {
            Some(skill_id) => {
                self.release(slot);
                skill_id
            }
            None => {
                Judge::new(self, slot, mind, tables, Moment::Acting)?
                    .pick_skill()?
                    .0
            }
        };
        self.chosen[usize::from(slot)] = skill_id;
        let skill = self.skill_of(slot, skill_id)?;
        let target = self.pick_target(slot, &skill)?;
        Ok(Some((skill, target)))
    }
}

impl<'e, 'a, 'r> Judge<'e, 'a, 'r> {
    fn new(
        engine: &'e mut Engine<'a, 'r>,
        slot: u8,
        mind: AiMind,
        tables: &'e AiTables<'e>,
        moment: Moment,
    ) -> Result<Self, SimError> {
        if mind.tactic > PLAIN_TACTIC {
            return Err(SimError::InvalidMind { slot });
        }
        let (level, intel) = if engine.uses_enemy_column(slot) {
            let instinct = engine.fighter(slot).scripted.instinct();
            (instinct, instinct * 2)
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
            moment,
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
            acting: self.moment == Moment::Acting,
        };
        for index in 0..AI_PATTERN_RULES {
            let rule = self.tables.pattern_rule(class, index).ok_or(missing)?;
            if rule.condition_id == AI_RULE_TERMINATOR {
                break;
            }
            if !self.tables.intel_allows(rule.condition_id, self.intel) {
                continue;
            }
            let Some(condition) = rulebook::find(rule.condition_id) else {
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
        if self.engine.released_skill(self.slot).is_some() {
            let foes = self.engine.foes_of(self.slot);
            let target = foes.iter().next().unwrap_or(self.slot);
            return Ok(self.settle(SKILL_ATTACK, target, None, 0));
        }
        let (skill_id, score, missing_conditions) = self.pick_skill()?;
        let skill = self.engine.skill_of(self.slot, skill_id)?;
        let target = self.engine.pick_target(self.slot, &skill)?;
        Ok(self.settle(skill_id, target, score, missing_conditions))
    }

    fn pick_skill(&mut self) -> Result<(u8, Option<i16>, u16), SimError> {
        if self.tactic == PLAIN_TACTIC {
            return Ok((self.strike_or_defend()?, None, 0));
        }
        if self.engine.uses_enemy_column(self.slot) {
            return self.pick_scripted();
        }
        let mut ranked = [(SKILL_ATTACK, AI_SCORE_VETO); MAX_CANDIDATES];
        let mut missing_conditions = 0u16;
        let fighter = *self.engine.fighter(self.slot);
        let tenses = fighter.traits.has(Traits::TENSES_ALONE);
        let common = [SKILL_ATTACK, SKILL_DEFEND]
            .into_iter()
            .chain(tenses.then_some(SKILL_PSYCHE_UP));
        for (entry, skill_id) in ranked.iter_mut().zip(common.chain(fighter.known_skills())) {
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
            None => self.strike_or_defend()?,
        };
        let skill_id = match skill_id {
            SKILL_DEFEND => self.weigh_a_guard()?,
            _ => skill_id,
        };
        Ok((skill_id, score, missing_conditions))
    }

    fn strike_or_defend(&mut self) -> Result<u8, SimError> {
        if self.level == 0 {
            Ok(SKILL_ATTACK)
        } else {
            self.weigh_a_guard()
        }
    }

    fn weigh_a_guard(&mut self) -> Result<u8, SimError> {
        let strikes = self.engine.should_strike(self.slot)? || self.moment == Moment::Acting;
        Ok(if strikes { SKILL_ATTACK } else { SKILL_DEFEND })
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
