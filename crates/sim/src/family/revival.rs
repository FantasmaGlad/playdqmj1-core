use crate::amount::saturate_i16;
use crate::deed::{Deed, HitKind};
use crate::engine::Engine;
use crate::family::{Flow, Rule};
use crate::fighter::Marks;
use crate::skill::Skill;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Revival {
    Chance,
    Sure,
    WholeSide,
    Prepared,
}

impl Revival {
    pub const fn from_formula(formula: u8) -> Self {
        match formula {
            36 => Self::Chance,
            37 => Self::Sure,
            38 => Self::WholeSide,
            _ => Self::Prepared,
        }
    }
}

pub(crate) fn seeks_fallen(skill: &Skill) -> bool {
    matches!(skill.rule, Some(Rule::Revival(revival)) if revival != Revival::Prepared)
        || skill.is(Rule::Special(
            crate::family::unique::Special::PrepareRevival,
        ))
}

impl Engine<'_, '_> {
    fn raise(&self, deed: &mut Deed, slot: u8, target: u8, amount: u16) {
        let hp = i32::from(self.fighter(target).hp);
        let hit = deed.hit(slot);
        hit.kind = HitKind::Revive;
        hit.amount = saturate_i16(i32::from(amount) - hp);
        hit.landed = true;
    }

    pub fn revive(&mut self, deed: &mut Deed, revival: Revival) -> Flow {
        let (actor, target) = (deed.actor, deed.target);
        let fighter = self.fighter(target);
        let (max_hp, fallen) = (fighter.max_hp, fighter.is_fallen());
        match revival {
            Revival::Chance | Revival::Sure => self.try_to_raise(deed, target, revival),
            Revival::WholeSide => {
                self.advance(deed);
                if target == actor {
                    return Flow::Finished;
                }
                if fallen {
                    self.raise(deed, target, target, max_hp);
                } else {
                    let missing = self.fighter(target).missing_hp();
                    let hit = deed.hit(target);
                    hit.kind = HitKind::Heal;
                    hit.amount = saturate_i16(missing);
                    hit.land();
                }
            }
            Revival::Prepared => {
                if !self.marked(actor, Marks::REVIVAL_GRANTED) {
                    return Flow::Resolve;
                }
                if fallen {
                    self.raise(deed, target, target, max_hp);
                }
                self.advance(deed);
            }
        }
        Flow::Resolve
    }

    fn try_to_raise(&mut self, deed: &mut Deed, slot: u8, revival: Revival) {
        let fighter = self.fighter(deed.target);
        let max_hp = fighter.max_hp;
        let willing = fighter.is_fallen();
        if willing && (revival == Revival::Sure || self.roll(100) < 60) {
            let amount = if revival == Revival::Sure {
                max_hp
            } else {
                max_hp.div_ceil(2)
            };
            self.raise(deed, slot, deed.target, amount);
        } else {
            deed.hit(slot).refuse();
        }
    }

    pub fn mirror_revive(&mut self, deed: &mut Deed, revival: Revival) {
        let actor = deed.actor;
        if matches!(revival, Revival::Chance | Revival::Sure) {
            self.try_to_raise(deed, actor, revival);
        } else {
            deed.hit(actor).amount = 0;
        }
    }

    pub fn grant_prepared_revival(&mut self, actor: u8, target: u8) {
        let anyone = self
            .side_members(crate::state::side_of(target))
            .iter()
            .any(|slot| self.fighter(slot).is_down());
        let granted = self.draw() & 1 == 1 && anyone;
        let marks = &mut self.fighter_mut(actor).marks;
        marks.clear(Marks::REVIVAL_GRANTED);
        if granted {
            marks.set(Marks::REVIVAL_GRANTED);
        }
    }
}
