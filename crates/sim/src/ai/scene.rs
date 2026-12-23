use crate::effects::Effect;
use crate::engine::{Engine, Slots};
use crate::error::SimError;
use crate::estimate::Edge;
use crate::fighter::Fighter;
use crate::rules::SKILL_ATTACK;
use crate::skill::Skill;
use crate::state::side_of;

fn mean(total: i32, count: i32) -> i32 {
    total.checked_div(count).unwrap_or(0)
}

impl Engine<'_, '_> {
    pub fn foes_of(&self, slot: u8) -> Slots {
        self.standing_members(1 - side_of(slot))
    }

    pub fn allies_of(&self, slot: u8) -> Slots {
        self.standing_members(side_of(slot))
    }

    pub fn others_of(&self, slot: u8) -> Slots {
        let mut others = Slots::default();
        for ally in self.allies_of(slot).iter() {
            if ally != slot {
                others.push(ally);
            }
        }
        others
    }

    pub fn tally(&self, slots: Slots, holds: impl Fn(&Fighter) -> bool) -> usize {
        slots
            .iter()
            .filter(|&slot| holds(self.fighter(slot)))
            .count()
    }

    pub fn any(&self, slots: Slots, holds: impl Fn(&Fighter) -> bool) -> bool {
        self.tally(slots, holds) != 0
    }

    pub fn all(&self, slots: Slots, holds: impl Fn(&Fighter) -> bool) -> bool {
        !self.any(slots, |fighter| !holds(fighter))
    }

    pub fn mean_of(&self, slots: Slots, value: impl Fn(&Fighter) -> i32) -> i32 {
        let total = slots.iter().map(|slot| value(self.fighter(slot))).sum();
        mean(total, i32::try_from(slots.iter().count()).unwrap_or(0))
    }

    pub fn felled_by(&mut self, slot: u8, skill: &Skill, foes: Slots) -> Result<usize, SimError> {
        let mut felled = 0;
        for foe in foes.iter() {
            let least = self.estimate(slot, foe, skill, Edge::Low)?;
            felled += usize::from(i32::from(self.fighter(foe).hp) <= least);
        }
        Ok(felled)
    }

    pub fn fells_any(&mut self, slot: u8, skill: &Skill, foes: Slots) -> Result<bool, SimError> {
        for foe in foes.iter() {
            if self.felled_by(slot, skill, Slots::one(foe))? != 0 {
                return Ok(true);
            }
        }
        Ok(false)
    }

    pub fn should_strike(&mut self, slot: u8) -> Result<bool, SimError> {
        let foes = self.foes_of(slot);
        let exposed = |foe: &Fighter| !foe.has(Effect::PhysicalCounter) && !foe.has(Effect::Shroud);
        if !self.any(foes, exposed) {
            return Ok(false);
        }
        let attack = self.rules.skill(SKILL_ATTACK)?;
        if self.felled_by(slot, &attack, foes)? > 1 {
            return Ok(true);
        }
        let mut doomed = true;
        for foe in foes.iter() {
            let least = self.estimate(foe, slot, &attack, Edge::Low)?;
            doomed &= least >= i32::from(self.fighter(slot).hp);
        }
        Ok(!doomed || self.roll(4) == 0)
    }

    pub fn outperforms_attack(&mut self, slot: u8, skill: &Skill) -> Result<bool, SimError> {
        let attack = self.rules.skill(SKILL_ATTACK)?;
        let (mut plain, mut special) = (i32::MAX, i32::MAX);
        for foe in self.foes_of(slot).iter() {
            plain = plain.min(self.estimate(slot, foe, &attack, Edge::Low)?);
            let amount = self.estimate(slot, foe, skill, Edge::Low)?;
            if amount > 0 {
                special = special.min(amount);
            }
        }
        Ok(special != i32::MAX && plain < special)
    }

    pub fn threatens_side(&mut self, slot: u8, edge: Edge) -> Result<bool, SimError> {
        let attack = self.rules.skill(SKILL_ATTACK)?;
        let mut worst: Option<(u8, i32)> = None;
        for foe in self.foes_of(slot).iter() {
            for ally in self.allies_of(slot).iter() {
                let amount = self.estimate(foe, ally, &attack, edge)?;
                let retained = match (worst, edge) {
                    (None, Edge::High) => amount > 0,
                    (None, Edge::Low) => true,
                    (Some((_, most)), Edge::High) => amount > most,
                    (Some((_, least)), Edge::Low) => amount < least,
                };
                if retained {
                    worst = Some((ally, self.estimate(foe, ally, &attack, edge)?));
                }
            }
        }
        Ok(worst.is_some_and(|(ally, amount)| {
            let fighter = self.fighter(ally);
            let left = i32::from(fighter.hp) - amount;
            left <= i32::from(fighter.max_hp >> 2) || left <= amount
        }))
    }
}
