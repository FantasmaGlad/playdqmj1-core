use crate::amount::saturate_i16;
use crate::effects::Effect;
use crate::engine::{Engine, Step};
use crate::error::SimError;
use crate::fighter::Fighter;
use crate::report::{ChangeSource, LogEvent, LossCause, LostCause};
use crate::skill::{Flags, Skill};
use crate::spec::Traits;
use crate::state::{StatKind, side_of};

const IDLE_SKILL: u8 = 235;
const STRIKE_FOE_SKILL: u8 = 234;
const STRIKE_FRIEND_SKILL: u8 = 233;

const GATES: [(Effect, LostCause); 4] = [
    (Effect::Paralysis, LostCause::Paralysis),
    (Effect::Sleep, LostCause::Sleep),
    (Effect::Confusion, LostCause::Confusion),
    (Effect::Pinned, LostCause::Pinned),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Gate {
    Open,
    Bewildered,
    Closed,
}

const fn nine_tenths(cost: i32) -> i32 {
    cost * 9 / 10
}

pub(crate) fn mp_cost(fighter: &Fighter, skill: &Skill) -> i32 {
    let mut cost = i32::from(skill.mp_cost);
    if cost < 0 {
        return cost;
    }
    let traits = fighter.traits;
    if traits.has(Traits::MP_SAVER) {
        cost = (cost * 3 + 3) / 4;
    }
    if traits.has(Traits::MP_MISER) {
        cost = (cost + 1) / 2;
    }
    if (32..=36).contains(&skill.id) && traits.has(Traits::BREATH_ADEPT) {
        cost = nine_tenths(cost);
    }
    if traits.is_element_adept(skill.element) {
        cost = nine_tenths(cost);
    }
    cost
}

pub(crate) fn can_afford(fighter: &Fighter, cost: i32) -> bool {
    if cost < 0 {
        fighter.mp != 0
    } else {
        i32::from(fighter.mp) >= cost
    }
}

impl Engine<'_, '_> {
    pub fn pass_gate(&mut self, slot: u8) -> Result<Gate, SimError> {
        for (effect, cause) in GATES {
            if !self.has(slot, effect) {
                continue;
            }
            let ended = self.count_down(slot, effect)?;
            if !ended || effect == Effect::Pinned {
                self.state.trail.target = slot;
            }
            if ended && effect == Effect::Pinned {
                self.fighter_mut(slot).refresh(StatKind::Defense);
            }
            if !ended && effect == Effect::Confusion {
                return Ok(Gate::Bewildered);
            }
            self.log.push(LogEvent::ActionLost { actor: slot, cause })?;
            return Ok(Gate::Closed);
        }
        if self.has(slot, Effect::Stun) {
            self.log.push(LogEvent::ActionLost {
                actor: slot,
                cause: LostCause::Stun,
            })?;
            self.lose(slot, Effect::Stun, LossCause::Expired)?;
            return Ok(Gate::Closed);
        }
        Ok(Gate::Open)
    }

    pub fn count_down(&mut self, slot: u8, effect: Effect) -> Result<bool, SimError> {
        let effects = &mut self.fighter_mut(slot).effects;
        let turns = effects.turns(effect);
        if turns == 0 {
            self.lose(slot, effect, LossCause::Expired)?;
            return Ok(true);
        }
        let level = effects.level(effect);
        effects.set(effect, level, turns - 1);
        Ok(false)
    }

    pub fn bewildered_skill(&mut self) -> u8 {
        match self.draw() & 7 {
            0 => IDLE_SKILL,
            1 | 2 => STRIKE_FOE_SKILL,
            _ => STRIKE_FRIEND_SKILL,
        }
    }

    pub fn obstacle(&self, slot: u8, skill: &Skill) -> Option<LostCause> {
        let fighter = self.fighter(slot);
        if !can_afford(fighter, mp_cost(fighter, skill)) {
            return Some(LostCause::NotEnoughMp);
        }
        let side_sealed = skill.has(Flags::SIDE_SEALED) && self.state.sides[side_of(slot)].sealed;
        let sealed = |effect, cause| {
            if fighter.has(effect) {
                Some(cause)
            } else {
                side_sealed.then_some(LostCause::SideSeal)
            }
        };
        if skill.has(Flags::SPELL) {
            sealed(Effect::SpellSeal, LostCause::SpellSeal)
        } else if skill.has(Flags::BREATH) {
            sealed(Effect::BreathSeal, LostCause::BreathSeal)
        } else {
            (skill.has(Flags::DANCE) && fighter.has(Effect::DanceSeal))
                .then_some(LostCause::DanceSeal)
        }
    }

    pub fn pay(&mut self, slot: u8, skill: &Skill) -> i16 {
        let cost = mp_cost(self.fighter(slot), skill);
        let fighter = self.fighter_mut(slot);
        let spent = match cost {
            0.. => {
                let price = u16::try_from(cost).unwrap_or(fighter.mp);
                fighter.mp = fighter.mp.saturating_sub(price);
                return 0;
            }
            -1 => fighter.mp,
            _ => fighter.mp.div_ceil(2),
        };
        fighter.mp -= spent;
        i16::try_from(spent).unwrap_or(i16::MAX)
    }

    pub fn log_payment(&mut self, slot: u8, before: u16) -> Step {
        let after = self.fighter(slot).mp;
        if before == after {
            return Ok(());
        }
        let delta = i32::from(after) - i32::from(before);
        self.log.push(LogEvent::MpChanged {
            target: slot,
            delta: saturate_i16(delta),
            source: ChangeSource::Action,
        })
    }
}
