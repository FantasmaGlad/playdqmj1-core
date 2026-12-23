use super::{Judge, Moment};
use crate::aim::MAX_INSTINCT;
use crate::digest::Fnv1a64;
use crate::engine::Engine;
use crate::error::SimError;
use crate::fighter::Fighter;
use crate::gate::{can_afford, mp_cost};
use crate::rules::SKILL_ATTACK;
use crate::skill::Flags;
use crate::state::{BattleState, side_of};

pub const SCRIPT_ACTIONS: usize = 6;
pub const SCRIPT_PATTERNS: u8 = 7;
const WEIGHTS: [[u32; SCRIPT_ACTIONS]; 4] = [
    [43, 43, 43, 43, 42, 42],
    [68, 58, 48, 38, 27, 17],
    [210, 29, 10, 4, 2, 1],
    [70, 70, 70, 16, 15, 15],
];
const CYCLE: u8 = 4;
const CYCLE_LENGTH: u32 = 6;
const ATTEMPTS: usize = 6;
const CUNNING_WISDOM: u16 = 691;
const PRUDENT_WISDOM: u16 = 71;
const EARLY_TURNS: u16 = 2;
const LATE_CATEGORY: u8 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FoeScript {
    pub actions: [u8; SCRIPT_ACTIONS],
    pub pattern: u8,
    pub instinct: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Scripted {
    pub script: Option<FoeScript>,
    turn: u16,
    step: u16,
}

impl Scripted {
    pub fn instinct(&self) -> u8 {
        self.script.map_or(0, |script| script.instinct)
    }

    pub fn hash_into(&self, hasher: &mut Fnv1a64) {
        let script = self.script.unwrap_or_default();
        hasher.write(&[
            u8::from(self.script.is_some()),
            script.pattern,
            script.instinct,
        ]);
        hasher.write(&script.actions);
        hasher.write_halves(&[self.turn, self.step]);
    }
}

impl BattleState {
    pub fn set_script(&mut self, slot: u8, script: FoeScript) -> Result<(), SimError> {
        let fighter = *self.occupied(slot)?;
        if script.pattern >= SCRIPT_PATTERNS || script.instinct > MAX_INSTINCT {
            return Err(SimError::InvalidMind { slot });
        }
        let unknown = |&&id: &&u8| id != SKILL_ATTACK && !fighter.knows(id);
        if let Some(&tokugi_id) = script.actions.iter().find(unknown) {
            return Err(SimError::UnknownSkill { slot, tokugi_id });
        }
        let wild = self.mode.is_solo() && side_of(slot) == 1;
        let step = if wild && script.pattern == CYCLE {
            let drawn = self.prng.next_u32(self.mode.uses_synced_prng());
            u16::try_from(drawn % CYCLE_LENGTH).unwrap_or(0)
        } else {
            0
        };
        self.fighters[usize::from(slot)].scripted = Scripted {
            script: Some(script),
            turn: self.turn.wrapping_add(1),
            step,
        };
        Ok(())
    }
}

impl FoeScript {
    fn learn(&mut self, forgotten: Option<u8>, skill_id: u8) {
        let mut places = self.actions.iter_mut().enumerate();
        let place = places.find(|(rank, held)| match forgotten {
            Some(forgotten) => **held == forgotten,
            None => *rank != 0 && **held == SKILL_ATTACK,
        });
        if let Some((_, held)) = place {
            *held = skill_id;
        }
    }
}

impl Fighter {
    pub fn learn(&mut self, skill_id: u8) {
        if let Some(script) = self.scripted.script.as_mut() {
            script.learn(self.learned, skill_id);
        }
        self.learned = Some(skill_id);
    }

    const fn step_mut(&mut self) -> &mut u16 {
        &mut self.scripted.step
    }
}

impl Engine<'_, '_> {
    fn recite(&mut self, slot: u8, script: FoeScript) -> u8 {
        let step = u32::from(self.fighter(slot).scripted.step);
        let place = match script.pattern {
            CYCLE => step % CYCLE_LENGTH,
            5 => (step % 3).wrapping_add(self.draw()) & 1,
            6 if step & 1 == 0 => 0,
            6 => self.roll(5) + 1,
            pattern => {
                let mut left = self.draw() & 0xFF;
                let weights = WEIGHTS[usize::from(pattern) % WEIGHTS.len()].iter();
                let passed = weights.take_while(|&&weight| {
                    let passes = left >= weight;
                    left = left.saturating_sub(if passes { weight } else { 0 });
                    passes
                });
                u32::try_from(passed.count()).unwrap_or(0)
            }
        };
        let place = usize::try_from(place).unwrap_or(0) % SCRIPT_ACTIONS;
        script.actions[place]
    }

    fn is_hindered(&mut self, slot: u8, skill_id: u8) -> Result<bool, SimError> {
        let skill = self.rules.skill(skill_id)?;
        self.state.trail.actor = slot;
        self.state.trail.skill = skill_id;
        let fighter = self.fighter(slot);
        let affordable = can_afford(fighter, mp_cost(fighter, &skill));
        Ok(!affordable || self.obstacle(slot, &skill).is_some())
    }

    fn follow_script(
        &mut self,
        slot: u8,
        script: FoeScript,
        moment: Moment,
    ) -> Result<u8, SimError> {
        let turn = self.state.turn.wrapping_add(1);
        let fighter = self.fighter_mut(slot);
        if fighter.scripted.turn != turn {
            fighter.scripted.turn = turn;
            *fighter.step_mut() = fighter.scripted.step.wrapping_add(1);
        }
        let wisdom = fighter.current.wisdom;
        let mut skill_id = self.recite(slot, script);
        if moment == Moment::Acting && self.rules.skill(skill_id)?.has(Flags::PRIORITY) {
            skill_id = SKILL_ATTACK;
        }
        if wisdom >= CUNNING_WISDOM && self.is_hindered(slot, skill_id)? {
            skill_id = self.recite(slot, script);
        }
        if wisdom >= PRUDENT_WISDOM && self.is_hindered(slot, skill_id)? {
            skill_id = SKILL_ATTACK;
        }
        let late = turn < EARLY_TURNS && self.rules.skill(skill_id)?.kind == LATE_CATEGORY;
        Ok(if late { SKILL_ATTACK } else { skill_id })
    }
}

impl Judge<'_, '_, '_> {
    pub(super) fn pick_scripted(&mut self) -> Result<(u8, Option<i16>, u16), SimError> {
        let slot = self.slot;
        let script = self.engine.fighter(slot).scripted.script;
        let script = script.ok_or(SimError::ScriptedFighter { slot })?;
        let mut missing_conditions = 0u16;
        let mut skill_id = self.engine.follow_script(slot, script, self.moment)?;
        for _ in 0..ATTEMPTS {
            let judged = self.score(skill_id)?;
            missing_conditions = missing_conditions.saturating_add(judged.missing_conditions);
            if let Some(score) = judged.score.filter(|&score| score >= 0) {
                return Ok((skill_id, Some(score), missing_conditions));
            }
            let step = self.engine.fighter_mut(slot).step_mut();
            *step = step.wrapping_add(1);
            skill_id = self.engine.follow_script(slot, script, self.moment)?;
        }
        Ok((self.strike_or_defend()?, None, missing_conditions))
    }
}
