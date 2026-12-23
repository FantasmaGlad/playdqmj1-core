use crate::amount::saturate_i16;
use crate::deed::{Deed, HitKind};
use crate::engine::{Engine, Slots};
use crate::family::Flow;
use crate::skill::Skill;
use crate::state::side_of;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Healing {
    Powered,
    Full,
}

impl Healing {
    pub const fn from_formula(formula: u8) -> Self {
        match formula {
            31 | 33 => Self::Full,
            _ => Self::Powered,
        }
    }
}

impl Engine<'_, '_> {
    pub fn heals_fully(&self, skill: &Skill, healing: Healing, target: u8) -> bool {
        let limited =
            self.uses_enemy_column(target) && skill.enemy_power.0 >= 1 && skill.enemy_power.1 >= 1;
        healing == Healing::Full && !limited
    }

    fn heal_hit(&self, deed: &mut Deed, slot: u8, target: u8, amount: i32) {
        let missing = self.fighter(target).missing_hp();
        let hit = deed.hit(slot);
        hit.kind = HitKind::Heal;
        hit.amount = saturate_i16(amount.min(missing));
        hit.land();
    }

    pub fn heal(&mut self, deed: &mut Deed, healing: Healing) -> Flow {
        for slot in self.reach(deed).iter() {
            let amount = if self.heals_fully(&deed.skill, healing, slot) {
                self.fighter(slot).missing_hp()
            } else {
                self.powered(deed, slot)
            };
            self.heal_hit(deed, slot, slot, amount);
        }
        Flow::Resolve
    }

    pub fn mirror_heal(&mut self, deed: &mut Deed, healing: Healing) {
        let target = deed.target;
        let slots = if deed.is_side_wide() {
            self.side_members(side_of(deed.actor))
        } else {
            Slots::one(deed.actor)
        };
        for slot in slots.iter() {
            deed.hit(slot).landed = false;
            if deed.is_side_wide() && !self.is_up(target) {
                continue;
            }
            let amount = if self.heals_fully(&deed.skill, healing, target) {
                self.fighter(target).missing_hp()
            } else {
                let raw = self.power_roll(slot, &deed.skill);
                self.answered_amount(deed, slot, raw)
            };
            self.heal_hit(deed, slot, target, amount);
        }
    }
}
