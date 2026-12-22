use crate::amount::saturate_i16;
use crate::deed::{Deed, HitKind};
use crate::effects::Effect;
use crate::engine::{Engine, Step};
use crate::error::SimError;
use crate::family::Flow;
use crate::fighter::{Marks, Standing};
use crate::report::{LogEvent, LossCause};
use crate::skill::Flags;
use crate::state::{MAX_SLOTS, side_of};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Special {
    PrepareRevival,
    PrepareHealing,
    ReleaseHealing,
    Memorize,
    Leave,
}

impl Special {
    pub const fn from_formula(formula: u8) -> Option<Self> {
        Some(match formula {
            170 => Self::PrepareRevival,
            171 => Self::PrepareHealing,
            175 => Self::Memorize,
            176 => Self::Leave,
            190 => Self::ReleaseHealing,
            _ => return None,
        })
    }
}

impl Engine<'_, '_> {
    pub fn perform_special(&mut self, deed: &mut Deed, special: Special) -> Result<Flow, SimError> {
        let actor = deed.actor;
        match special {
            Special::PrepareRevival => self.gain(actor, Effect::PreparedRevival, 1, 1)?,
            Special::PrepareHealing => {
                let level = match self.roll(10) {
                    0..=4 => 1,
                    5..=7 => 2,
                    _ => 3,
                };
                self.gain(actor, Effect::PreparedHealing, level, 1)?;
            }
            Special::Memorize => self.gain(actor, Effect::Memorizing, 1, 0)?,
            Special::Leave => {
                self.fighter_mut(actor).standing = Standing::Gone;
                self.log.push(LogEvent::Left { target: actor })?;
            }
            Special::ReleaseHealing => {
                self.release_healing(deed);
                return Ok(Flow::Resolve);
            }
        }
        Ok(Flow::Finished)
    }

    fn release_healing(&mut self, deed: &mut Deed) {
        let (actor, skill) = (deed.actor, deed.skill);
        let level = self.fighter(actor).effects.level(Effect::PreparedHealing);
        for slot in self.reach(deed).iter() {
            let max_hp = i32::from(self.fighter(slot).max_hp);
            let share = match level {
                2 => max_hp * 3 / 5,
                3 => max_hp * 2 / 5,
                _ => max_hp,
            };
            let amount = self.tension_bonus(actor, slot, &skill, side_of(actor), share);
            self.spend_tension(actor, &skill);
            let missing = self.fighter(slot).missing_hp();
            let hit = deed.hit(slot);
            hit.kind = HitKind::Heal;
            hit.amount = saturate_i16(amount.min(missing));
            hit.land();
        }
    }

    pub fn watch(&mut self, deed: &Deed) -> Step {
        for slot in (0u8..).take(MAX_SLOTS) {
            if slot == deed.actor
                || self.fighter(slot).is_down()
                || !self.has(slot, Effect::Memorizing)
            {
                continue;
            }
            let skill = &deed.skill;
            if skill.has(Flags::MEMORABLE) && !self.fighter(slot).knows(skill.id) {
                self.fighter_mut(slot).learned = Some(skill.id);
            }
            self.lose(slot, Effect::Memorizing, LossCause::Consumed)?;
            self.fighter_mut(slot).marks.set(Marks::MEMORIZED);
        }
        Ok(())
    }
}
