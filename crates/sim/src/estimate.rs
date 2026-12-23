use crate::amount::{capped, percent, staged};
use crate::damage::physical_span;
use crate::deed::Deed;
use crate::effects::Effect;
use crate::engine::Engine;
use crate::error::SimError;
use crate::family::Rule;
use crate::family::level::LevelForce;
use crate::family::power::wise_power;
use crate::fighter::Marks;
use crate::skill::{Flags, Skill};
use crate::state::{StatKind, side_of};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Edge {
    Low,
    High,
}

impl Edge {
    const fn pick(self, low: i32, high: i32) -> i32 {
        match self {
            Self::Low => low,
            Self::High => high,
        }
    }
}

impl Engine<'_, '_> {
    pub fn estimate(
        &mut self,
        actor: u8,
        target: u8,
        skill: &Skill,
        edge: Edge,
    ) -> Result<i32, SimError> {
        let amount = if skill.has(Flags::PHYSICAL) {
            self.estimate_blow(actor, target, skill, edge)?
        } else {
            self.estimate_power(actor, target, skill, edge)?
        };
        Ok(capped(amount, skill.cap))
    }

    fn estimate_blow(
        &mut self,
        actor: u8,
        target: u8,
        skill: &Skill,
        edge: Edge,
    ) -> Result<i32, SimError> {
        let attack = self.fighter(actor).current.attack;
        let defense = self.fighter(target).current.defense;
        let half = i32::from(defense >> 1);
        let base = if (i32::from(attack) - half) >> 1 < 1 {
            edge.pick(0, 1)
        } else if let Some(gap) = physical_span(attack, defense) {
            (gap >> 1) + edge.pick(-(gap >> 5) - 1, (gap >> 5) + 1)
        } else {
            edge.pick(0, i32::from(attack >> 4))
        };
        let boosted = self.adept_bonus(actor, skill, base);
        let raised = self.expected_tension(actor, target, boosted)?;
        let sighted = self.state.trail.target;
        let mut scratch = Deed::new(actor, sighted, *skill);
        let armed = self.weapon_bonus(&mut scratch, actor, target, target, raised)?;
        self.doomed[usize::from(target)] |= scratch.seen(target).landed;
        let amount = match skill.rule {
            Some(Rule::Physical(blow)) => blow.estimated(armed, self.fighter(target).family),
            Some(Rule::Level(LevelForce::Flat)) => {
                let level = i32::from(self.fighter(actor).level);
                let raw = level * 2 + edge.pick(160, 201);
                self.expected_tension(actor, target, raw)?
            }
            _ => armed,
        };
        let mut amount = self.resisted_aimed(target, skill, amount, sighted);
        let stage = self.fighter(actor).stages.get(StatKind::Attack).level;
        let staged_skill = skill.has(Flags::ATTACK_STAGE);
        if stage > 0 && staged_skill {
            amount = staged(amount, stage);
        }
        if !staged_skill || self.marked(actor, Marks::CRITICAL) {
            amount = self.against_metal(skill, target, actor, amount).0;
        }
        if skill.has(Flags::BRACED) && self.fighter(target).tension >= 4 {
            amount = percent(amount, 70);
        }
        Ok(amount)
    }

    fn expected_tension(&self, actor: u8, target: u8, amount: i32) -> Result<i32, SimError> {
        let trail = self.state.trail;
        let latest = self.rules.skill(trail.skill)?;
        Ok(self.tension_bonus(actor, target, &latest, side_of(trail.actor), amount))
    }

    fn estimate_power(
        &self,
        actor: u8,
        target: u8,
        skill: &Skill,
        edge: Edge,
    ) -> Result<i32, SimError> {
        let fighter = self.fighter(actor);
        let level = i32::from(fighter.level);
        let raw = match skill.rule {
            Some(Rule::Level(LevelForce::SpentMana)) => i32::from(fighter.mp) * 2,
            Some(Rule::Level(LevelForce::Swing { floor, spread })) => {
                let base = level * 2 + floor;
                let gap = percent(base, spread - 1);
                base + edge.pick(-gap, gap)
            }
            _ => self.estimate_table(actor, skill, edge),
        };
        let boosted = self.adept_bonus(actor, skill, raw);
        let raised = self.expected_tension(actor, target, boosted)?;
        let amount = self.resisted_aimed(target, skill, raised, self.state.trail.target);
        Ok(if skill.has(Flags::BARRED) {
            amount >> self.fighter(target).effects.level(Effect::BreathBarrier)
        } else {
            amount
        })
    }

    fn estimate_table(&self, actor: u8, skill: &Skill, edge: Edge) -> i32 {
        let (low, high) = if self.uses_enemy_column(actor) {
            skill.enemy_power
        } else {
            skill.player_power
        };
        let (low, high) = (i32::from(low), i32::from(high));
        let wisdom = i32::from(self.fighter(actor).current.wisdom);
        let bounds = (i32::from(skill.wisdom.0), i32::from(skill.wisdom.1));
        let base = if bounds == (0, 0) {
            edge.pick(low, high)
        } else {
            wise_power(wisdom, bounds, (low, high))
        };
        let variance = i32::from(skill.variance);
        (base + edge.pick(-variance, variance)).max(0)
    }
}
