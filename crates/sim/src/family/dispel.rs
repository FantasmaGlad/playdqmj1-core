use crate::deed::{Deed, HitKind};
use crate::effects::Effect;
use crate::engine::{Engine, Step};
use crate::error::SimError;
use crate::family::{Flow, Rule};
use crate::fighter::Marks;
use crate::report::{LossCause, SideEffect};
use crate::state::{StatKind, side_of};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Dispel {
    Cleanse,
    Side,
    Everyone,
}

const BURDENS: [Effect; 11] = [
    Effect::Sleep,
    Effect::Paralysis,
    Effect::Confusion,
    Effect::Poison,
    Effect::Blindness,
    Effect::SpellSeal,
    Effect::DanceSeal,
    Effect::BreathSeal,
    Effect::WeakenedResistance,
    Effect::Pinned,
    Effect::CriticalWard,
];

const DISPELLED: [Effect; 22] = [
    Effect::ActionWard,
    Effect::Confusion,
    Effect::Blindness,
    Effect::SpellSeal,
    Effect::BreathBarrier,
    Effect::FortifiedResistance,
    Effect::WeakenedResistance,
    Effect::SpellMirror,
    Effect::Shroud,
    Effect::PhysicalCounter,
    Effect::Pinned,
    Effect::Stun,
    Effect::Dodge,
    Effect::DanceSeal,
    Effect::BreathSeal,
    Effect::Regeneration,
    Effect::CriticalWard,
    Effect::DeepBreath,
    Effect::Exposed,
    Effect::Memorizing,
    Effect::PreparedRevival,
    Effect::PreparedHealing,
];

impl Dispel {
    pub const fn from_formula(formula: u8) -> Self {
        match formula {
            158 => Self::Cleanse,
            160 => Self::Side,
            _ => Self::Everyone,
        }
    }
}

impl Engine<'_, '_> {
    fn is_burdened(&self, slot: u8) -> bool {
        let fighter = self.fighter(slot);
        BURDENS.iter().any(|&effect| fighter.has(effect))
            || fighter.stages.stages().iter().any(|stage| stage.level < 0)
    }

    fn is_altered(&self, slot: u8) -> bool {
        let fighter = self.fighter(slot);
        let side = &self.state.sides[side_of(slot)];
        side.sealed
            || side.headwind
            || side.interceptor.is_some()
            || fighter.tension != 0
            || DISPELLED.iter().any(|&effect| fighter.has(effect))
            || fighter.stages.stages().iter().any(|stage| stage.level != 0)
    }

    pub fn dispel(&mut self, deed: &mut Deed, dispel: Dispel) -> Result<Flow, SimError> {
        for slot in self.side_members(side_of(deed.target)).iter() {
            deed.hit(slot).kind = HitKind::Change;
            if self.fighter(slot).is_down() {
                continue;
            }
            let landed = match dispel {
                Dispel::Cleanse => self.is_burdened(slot),
                Dispel::Side => self.is_altered(slot),
                Dispel::Everyone => true,
            };
            deed.hit(slot).landed = landed;
            if landed && dispel == Dispel::Cleanse {
                self.cleanse(slot)?;
            }
        }
        if dispel == Dispel::Everyone {
            self.seal_side(side_of(deed.target))?;
        }
        Ok(Flow::Resolve)
    }

    fn cleanse(&mut self, slot: u8) -> Step {
        if self.fighter(slot).is_dazed() {
            self.end_turn_of(slot);
        }
        self.lose_all(slot, &BURDENS, LossCause::Cured)?;
        for &stat in StatKind::ALL {
            if self.fighter(slot).stages.get(stat).level < 0 {
                self.reset_stage(slot, stat)?;
            }
        }
        Ok(())
    }

    fn seal_side(&mut self, side: usize) -> Step {
        self.calm_side(side)?;
        self.state.sides[side].sealed = true;
        self.log_side(side, SideEffect::Seal, true)
    }

    fn calm_side(&mut self, side: usize) -> Step {
        if core::mem::take(&mut self.state.sides[side].headwind) {
            self.log_side(side, SideEffect::Headwind, false)?;
        }
        if core::mem::take(&mut self.state.sides[side].sealed) {
            self.log_side(side, SideEffect::Seal, false)?;
        }
        self.dismiss_side_interceptor(side)
    }

    pub fn apply_dispel(&mut self, deed: &Deed, dispel: Dispel) -> Step {
        if dispel == Dispel::Cleanse {
            return Ok(());
        }
        for slot in self.side_members(side_of(deed.target)).iter() {
            if !self.fighter(slot).is_down() && self.is_altered(slot) {
                self.strip(slot)?;
            }
        }
        Ok(())
    }

    fn strip(&mut self, slot: u8) -> Step {
        let fighter = self.fighter(slot);
        if [
            Effect::Confusion,
            Effect::Shroud,
            Effect::PreparedRevival,
            Effect::PreparedHealing,
        ]
        .iter()
        .any(|&effect| fighter.has(effect))
        {
            self.end_turn_of(slot);
        }
        self.lose_all(slot, &DISPELLED, LossCause::Dispelled)?;
        self.fighter_mut(slot)
            .marks
            .clear(Marks::WARD_HIT | Marks::REVIVAL_GRANTED);
        for &stat in StatKind::ALL {
            self.reset_stage(slot, stat)?;
        }
        self.calm_side(side_of(slot))
    }

    pub fn finish_dispel(&mut self, deed: &Deed) -> Step {
        match deed.skill.rule {
            Some(Rule::Dispel(Dispel::Side)) => {
                for slot in self.side_members(side_of(deed.target)).iter() {
                    if deed.seen(slot).landed {
                        self.drop_tension(slot)?;
                    }
                }
                Ok(())
            }
            Some(Rule::Dispel(Dispel::Everyone)) => {
                let side = side_of(deed.actor);
                for slot in self.side_members(side).iter() {
                    if !self.fighter(slot).is_down() {
                        self.strip(slot)?;
                    }
                }
                self.seal_side(side)
            }
            _ => Ok(()),
        }
    }
}
