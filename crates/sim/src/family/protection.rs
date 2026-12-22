use crate::chance::Lasting;
use crate::deed::{Deed, HitKind};
use crate::effects::Effect;
use crate::engine::{Engine, Step};
use crate::error::SimError;
use crate::family::Flow;
use crate::fighter::Marks;
use crate::report::{LogEvent, LossCause, SideEffect};
use crate::state::side_of;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Protection {
    Guard,
    PhysicalCounter,
    Bulwark,
    Mirror,
    Shroud,
    Barrier(u8),
    Fortification,
    Dodge,
    DeepBreath,
    Headwind,
    ActionWard,
    Interception,
    CriticalWard,
    Regeneration,
}

const MAX_BARRIER: u8 = 2;

impl Protection {
    pub const fn from_formula(formula: u8) -> Option<Self> {
        Some(match formula {
            63 => Self::Mirror,
            66 => Self::Shroud,
            67 => Self::Barrier(1),
            68 => Self::Barrier(2),
            78 => Self::Fortification,
            142 => Self::PhysicalCounter,
            143 => Self::Bulwark,
            154 => Self::Dodge,
            162 => Self::DeepBreath,
            167 => Self::Headwind,
            168 => Self::ActionWard,
            169 => Self::Interception,
            172 => Self::CriticalWard,
            173 => Self::Regeneration,
            _ => return None,
        })
    }

    pub const fn survives_return(self) -> bool {
        !matches!(self, Self::CriticalWard | Self::Regeneration)
    }
}

impl Engine<'_, '_> {
    pub fn protect(&mut self, deed: &mut Deed, protection: Protection) -> Result<Flow, SimError> {
        let (actor, target) = (deed.actor, deed.target);
        match protection {
            Protection::Guard => self.gain(actor, Effect::Guard, 1, 0)?,
            Protection::PhysicalCounter => self.gain(actor, Effect::PhysicalCounter, 1, 0)?,
            Protection::Bulwark => self.gain(actor, Effect::Bulwark, 1, 0)?,
            Protection::Dodge => {
                let turns = self.lasting(Lasting::LONG);
                self.gain(target, Effect::Dodge, 1, turns)?;
            }
            Protection::Interception => {
                self.state.sides[side_of(target)].interceptor = Some(actor);
                self.log_side(side_of(target), SideEffect::Interceptor, true)?;
            }
            Protection::DeepBreath => {
                self.gain(actor, Effect::DeepBreath, 1, 1)?;
                return Ok(Flow::Settled);
            }
            Protection::ActionWard => {
                self.fighter_mut(actor).marks.clear(Marks::WARD_HIT);
                self.gain(actor, Effect::ActionWard, 1, 0)?;
                return Ok(Flow::Settled);
            }
            Protection::Headwind => {
                self.state.sides[side_of(target)].headwind = true;
                self.log_side(side_of(target), SideEffect::Headwind, true)?;
                return Ok(Flow::Resolve);
            }
            other => {
                self.weigh_protection(deed, other, target);
                return Ok(Flow::Resolve);
            }
        }
        Ok(Flow::Finished)
    }

    pub fn log_side(&mut self, side: usize, effect: SideEffect, active: bool) -> Step {
        self.log.push(LogEvent::SideEffectChanged {
            side: u8::from(side != 0),
            effect,
            active,
        })
    }

    pub fn dismiss_interceptor(&mut self, slot: u8) -> Step {
        let side = side_of(slot);
        if self.state.sides[side].interceptor == Some(slot) {
            self.dismiss_side_interceptor(side)?;
        }
        Ok(())
    }

    pub fn dismiss_side_interceptor(&mut self, side: usize) -> Step {
        if self.state.sides[side].interceptor.take().is_some() {
            self.log_side(side, SideEffect::Interceptor, false)?;
        }
        Ok(())
    }

    fn weigh_protection(&self, deed: &mut Deed, protection: Protection, slot: u8) {
        let current = self
            .fighter(deed.target)
            .effects
            .level(Effect::BreathBarrier);
        let hit = deed.hit(slot);
        hit.landed = true;
        hit.kind = HitKind::Change;
        hit.amount = match protection {
            Protection::Barrier(levels) => {
                i16::from(levels.min(MAX_BARRIER.saturating_sub(current)))
            }
            _ => 0,
        };
    }

    pub fn mirror_protection(&self, deed: &mut Deed, protection: Protection) {
        let actor = deed.actor;
        self.weigh_protection(deed, protection, actor);
    }

    pub fn apply_protection(&mut self, deed: &Deed, protection: Protection) -> Step {
        if deed.seen(deed.target).turned {
            return Ok(());
        }
        self.settle_protection(deed, protection, deed.target)
    }

    pub fn settle_protection(&mut self, deed: &Deed, protection: Protection, proof: u8) -> Step {
        let hit = deed.seen(proof);
        let (target, own) = (deed.target, u8::from(deed.actor == deed.target));
        if let Protection::Barrier(_) = protection {
            if hit.kind != HitKind::Change {
                return Ok(());
            }
            let gained = hit.amount.clamp(0, i16::from(MAX_BARRIER));
            let raised = u8::try_from(gained).unwrap_or(0)
                + self.fighter(target).effects.level(Effect::BreathBarrier);
            let turns = self.lasting(Lasting::LONG) + own;
            return self.gain(target, Effect::BreathBarrier, raised, turns);
        }
        if !hit.landed {
            return Ok(());
        }
        let (effect, extra) = match protection {
            Protection::Mirror => (Effect::SpellMirror, 0),
            Protection::CriticalWard => (Effect::CriticalWard, 0),
            Protection::Regeneration => (Effect::Regeneration, 0),
            Protection::Fortification => (Effect::FortifiedResistance, own),
            Protection::Shroud => return self.gain(target, Effect::Shroud, 1, 0),
            _ => return Ok(()),
        };
        if effect == Effect::FortifiedResistance && self.has(target, Effect::WeakenedResistance) {
            return self.lose(target, Effect::WeakenedResistance, LossCause::Dispelled);
        }
        let turns = self.lasting(Lasting::LONG) + extra;
        self.gain(target, effect, 1, turns)
    }
}
