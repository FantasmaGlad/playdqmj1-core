use crate::amount::{percent, saturate_i16};
use crate::deed::{Deed, HitKind};
use crate::effects::Effect;
use crate::engine::{Engine, Step};
use crate::error::SimError;
use crate::family::{Flow, Rule};
use crate::fighter::Marks;
use crate::skill::{Flags, Skill};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Gamble {
    Reckless,
    Assassination,
    LifeForLife,
    SharedWound,
}

impl Gamble {
    pub const fn from_formula(formula: u8) -> Self {
        match formula {
            101 => Self::Reckless,
            102 => Self::Assassination,
            145 => Self::LifeForLife,
            _ => Self::SharedWound,
        }
    }
}

pub(crate) fn heavy_wound(hp: u16) -> i32 {
    percent(i32::from(hp), 80) + 1
}

pub(crate) fn near_death(hp: u16) -> i32 {
    (i32::from(hp) - 1).max(1)
}

pub(crate) fn can_be_critical(skill: &Skill) -> bool {
    skill.has(Flags::CRITICAL) || skill.is(Rule::Gamble(Gamble::Reckless))
}

impl Engine<'_, '_> {
    pub fn arm_reckless(&mut self, deed: &Deed) {
        let actor = deed.actor;
        if deed.skill.is(Rule::Gamble(Gamble::Reckless))
            && !self.has(actor, Effect::CriticalWard)
            && self.draw() & 7 >= 6
        {
            self.fighter_mut(actor).marks.set(Marks::CRITICAL);
        }
    }

    pub fn gamble(&mut self, deed: &mut Deed, gamble: Gamble) -> Result<Flow, SimError> {
        let (actor, target) = (deed.actor, deed.target);
        match gamble {
            Gamble::Reckless => {
                let warded = self.has(actor, Effect::CriticalWard);
                if !warded && self.marked(actor, Marks::CRITICAL) {
                    self.critical_blow(deed)?;
                } else if self.roll(6) < 2 {
                    self.plain_strike(deed, target)?;
                } else {
                    blank(deed, target);
                }
            }
            Gamble::Assassination => {
                if self.roll(8) == 0 && self.succeeds(&deed.skill, target) {
                    slay(deed, target);
                } else {
                    self.plain_strike(deed, target)?;
                }
            }
            Gamble::LifeForLife => {
                blank(deed, target);
                let amount = if self.succeeds(&deed.skill, target) {
                    near_death(self.fighter(target).hp)
                } else {
                    0
                };
                self.force_wound(deed, target, target, amount)?;
            }
            Gamble::SharedWound => {
                blank(deed, target);
                deed.hit(target).amount = saturate_i16(heavy_wound(self.fighter(target).hp));
                self.resist_into(deed, target, target);
                let amount = i32::from(deed.seen(target).amount);
                self.force_wound(deed, target, target, amount)?;
            }
        }
        Ok(Flow::Resolve)
    }

    fn force_wound(&mut self, deed: &mut Deed, slot: u8, target: u8, amount: i32) -> Step {
        let actor = deed.actor;
        let amount = self.weapon_bonus(deed, actor, target, slot, amount)?;
        let hit = deed.hit(slot);
        hit.amount = saturate_i16(amount);
        hit.land();
        Ok(())
    }

    pub fn mirror_gamble(&mut self, deed: &mut Deed, gamble: Gamble) -> Step {
        let (actor, target) = (deed.actor, deed.target);
        deed.hit(actor).landed = false;
        match gamble {
            Gamble::Reckless => {
                let warded = self.has(target, Effect::CriticalWard);
                if !warded && self.marked(target, Marks::CRITICAL) {
                    self.answer_critical(deed);
                } else if self.roll(6) < 2 {
                    self.answer_blow(deed, actor);
                } else {
                    blank(deed, actor);
                }
                Ok(())
            }
            Gamble::Assassination => {
                if self.roll(8) == 0 && self.succeeds(&deed.skill, target) {
                    slay(deed, actor);
                } else {
                    self.answer_blow(deed, actor);
                }
                Ok(())
            }
            Gamble::LifeForLife => {
                blank(deed, actor);
                let amount = if !self.succeeds(&deed.skill, target) {
                    0
                } else if self.fighter(actor).hp < 2 {
                    1
                } else {
                    i32::from(self.fighter(target).hp) - 1
                };
                self.force_wound(deed, actor, target, amount)
            }
            Gamble::SharedWound => {
                blank(deed, actor);
                let raw = heavy_wound(self.fighter(target).hp);
                let amount = self.resisted_answer(target, &deed.skill, raw);
                self.force_wound(deed, actor, target, amount)
            }
        }
    }

    fn answer_critical(&mut self, deed: &mut Deed) {
        let (actor, target, skill) = (deed.actor, deed.target, deed.skill);
        let attack = i32::from(self.fighter(actor).current.attack);
        let share = self.roll_i32(10) + 95;
        let critical = self.resisted_answer(target, &skill, percent(attack, share));
        let raw = self.physical_roll(actor, target);
        let ordinary = self.answered_amount(deed, actor, raw);
        let hit = deed.hit(actor);
        hit.kind = HitKind::Damage;
        hit.amount = saturate_i16(critical.max(ordinary));
        hit.land();
        self.spend_tension(actor, &skill);
    }
}

fn blank(deed: &mut Deed, slot: u8) {
    let hit = deed.hit(slot);
    hit.kind = HitKind::Damage;
    hit.amount = 0;
}

fn slay(deed: &mut Deed, slot: u8) {
    let hit = deed.hit(slot);
    hit.kind = HitKind::Death;
    hit.landed = true;
}
