use crate::amount::{capped, saturate_i16};
use crate::deed::{Deed, HitKind};
use crate::effects::Effect;
use crate::engine::Engine;
use crate::family::Flow;
use crate::skill::Skill;
use crate::state::side_of;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Force {
    Plain,
    SoloAnswer,
    Breath,
}

impl Force {
    pub const fn from_formula(formula: u8) -> Self {
        match formula {
            6 => Self::SoloAnswer,
            69..=76 => Self::Breath,
            _ => Self::Plain,
        }
    }
}

impl Engine<'_, '_> {
    pub fn power_roll(&mut self, caster: u8, skill: &Skill) -> i32 {
        let (low, high) = if self.uses_enemy_column(caster) {
            skill.enemy_power
        } else {
            skill.player_power
        };
        let (low, high) = (i32::from(low), i32::from(high));
        let (dull, bright) = (i32::from(skill.wisdom.0), i32::from(skill.wisdom.1));
        let wisdom = i32::from(self.fighter(caster).current.wisdom);
        let base = if dull == 0 && bright == 0 {
            low + self.roll_i32(high - low + 1)
        } else {
            wise_power(wisdom, (dull, bright), (low, high))
        };
        let variance = i32::from(skill.variance);
        (base + self.roll_i32(variance * 2 + 1) - variance).max(0)
    }

    pub fn powered(&mut self, deed: &Deed, target: u8) -> i32 {
        let (actor, skill) = (deed.actor, &deed.skill);
        let raw = self.power_roll(actor, skill);
        let raw = self.adept_bonus(actor, skill, raw);
        let amount = self.tension_bonus(actor, target, skill, side_of(actor), raw);
        self.spend_tension(actor, skill);
        capped(amount, skill.cap)
    }

    fn deep_breath(&mut self, breather: u8, amount: i32) -> i32 {
        if self.has(breather, Effect::DeepBreath) {
            amount * (self.roll_i32(50) + 200) / 100
        } else {
            amount
        }
    }

    pub fn unleash(&mut self, deed: &mut Deed, force: Force) -> Flow {
        if force == Force::Breath {
            self.breathe(deed);
            return Flow::Resolve;
        }
        for slot in self.reach(deed).iter() {
            let amount = self.powered(deed, slot);
            self.strike_hit(deed, slot, amount);
        }
        Flow::Resolve
    }

    fn breathe(&mut self, deed: &mut Deed) {
        let slots = self.reach(deed);
        for slot in slots.iter() {
            let judge = self.interceptor_for(deed, slot).unwrap_or(slot);
            let raw = self.powered(deed, slot);
            deed.hit(slot).kind = HitKind::Damage;
            deed.hit(slot).amount = saturate_i16(self.deep_breath(deed.actor, raw));
            self.resist_into(deed, judge, slot);
        }
        for slot in slots.iter() {
            let judge = self.interceptor_for(deed, slot).unwrap_or(slot);
            let kind = deed.seen(judge).kind;
            let hit = deed.hit(slot);
            hit.kind = kind;
            hit.land();
        }
    }

    pub fn mirror_unleash(&mut self, deed: &mut Deed, force: Force) {
        let slots = if deed.is_side_wide() {
            self.standing_members(side_of(deed.actor))
        } else {
            crate::engine::Slots::one(deed.actor)
        };
        for slot in slots.iter() {
            let caster = if force == Force::SoloAnswer {
                deed.actor
            } else {
                slot
            };
            let raw = self.power_roll(caster, &deed.skill);
            let mut amount = self.answered_amount(deed, caster, raw);
            if force == Force::Breath {
                amount = self.deep_breath(deed.target, amount);
            }
            self.answer_with(deed, slot, amount);
        }
    }
}

pub(crate) fn wise_power(wisdom: i32, (dull, bright): (i32, i32), (low, high): (i32, i32)) -> i32 {
    if wisdom < dull {
        low
    } else if wisdom > bright {
        high
    } else {
        let share = ((wisdom - dull) * 100)
            .checked_div(bright - dull)
            .unwrap_or(0);
        low + share * (high - low) / 100
    }
}
