use crate::amount::{capped, percent, saturate_i16};
use crate::deed::{Deed, HitKind};
use crate::engine::{Engine, Slots};
use crate::family::Flow;
use crate::state::side_of;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LevelForce {
    Flat,
    Swing { floor: i32, spread: i32 },
    SpentMana,
}

impl LevelForce {
    pub const fn from_formula(formula: u8) -> Self {
        match formula {
            77 => Self::SpentMana,
            130 | 133 | 136 | 139 => Self::Swing {
                floor: 25,
                spread: 11,
            },
            131 | 134 | 137 | 140 => Self::Swing {
                floor: 20,
                spread: 21,
            },
            132 | 135 | 138 | 141 => Self::Swing {
                floor: 120,
                spread: 11,
            },
            _ => Self::Flat,
        }
    }
}

impl Engine<'_, '_> {
    fn level_roll(&mut self, deed: &Deed, wielder: u8, force: LevelForce) -> i32 {
        let level = i32::from(self.fighter(wielder).level);
        match force {
            LevelForce::Flat => level + 160 + self.roll_i32(41),
            LevelForce::Swing { floor, spread } => {
                let base = level * 2 + floor;
                let gap = percent(base, self.roll_i32(spread));
                if self.draw() & 1 == 1 {
                    base - gap
                } else {
                    base + gap
                }
            }
            LevelForce::SpentMana => i32::from(deed.spent_mp) * 2,
        }
    }

    pub fn unleash_by_level(&mut self, deed: &mut Deed, force: LevelForce) -> Flow {
        let (actor, skill) = (deed.actor, deed.skill);
        for slot in self.reach(deed).iter() {
            let raw = self.level_roll(deed, actor, force);
            let boosted = if matches!(force, LevelForce::Swing { .. }) {
                self.adept_bonus(actor, &skill, raw)
            } else {
                raw
            };
            let amount = self.tension_bonus(actor, slot, &skill, side_of(actor), boosted);
            deed.hit(slot).kind = HitKind::Damage;
            deed.hit(slot).amount = saturate_i16(amount);
            self.resist_into(deed, slot, slot);
            self.spend_tension(actor, &skill);
            let hit = deed.hit(slot);
            if matches!(force, LevelForce::Swing { .. }) {
                hit.amount = saturate_i16(capped(i32::from(hit.amount), skill.cap)).max(0);
            }
            hit.land();
        }
        Flow::Resolve
    }

    pub fn mirror_level(&mut self, deed: &mut Deed, force: LevelForce) {
        let (actor, target, skill) = (deed.actor, deed.target, deed.skill);
        let group = deed.is_side_wide();
        let slots = if group {
            self.standing_members(side_of(actor))
        } else {
            Slots::one(actor)
        };
        for slot in slots.iter() {
            let swings = matches!(force, LevelForce::Swing { .. });
            let wielder = if swings { slot } else { target };
            let raiser = if group && force == LevelForce::Flat {
                slot
            } else {
                actor
            };
            let rolled = self.level_roll(deed, wielder, force);
            let carried = match (force, group) {
                (LevelForce::Flat, true) | (LevelForce::Swing { .. }, false) => {
                    i32::from(deed.seen(target).amount)
                }
                (LevelForce::Swing { .. }, true) => self.adept_bonus(actor, &skill, rolled),
                _ => rolled,
            };
            let amount = self.tension_bonus(raiser, target, &skill, side_of(actor), carried);
            self.answer_with(deed, slot, amount);
            if swings {
                let hit = deed.hit(slot);
                hit.amount = saturate_i16(capped(i32::from(hit.amount), skill.cap)).max(0);
            }
        }
    }
}
