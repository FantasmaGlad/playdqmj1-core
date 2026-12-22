use crate::deed::Deed;
use crate::effects::Effect;
use crate::engine::Engine;
use crate::error::SimError;
use crate::fighter::Marks;
use crate::report::MissCause;
use crate::rules::SKILL_ATTACK;
use crate::skill::{Flags, Scope, Skill};
use crate::spec::Traits;
use crate::state::side_of;

const UNBLOWN_BREATHS: [u8; 3] = [173, 178, 180];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Screen {
    Clear,
    Blocked,
    Blinded,
}

pub(crate) fn blows(skill: &Skill) -> bool {
    skill.has(Flags::BREATH) && !UNBLOWN_BREATHS.contains(&skill.id)
}

const fn dodge_odds(gap: i32) -> u32 {
    match gap {
        i32::MIN..50 => 80,
        50..100 => 64,
        100..150 => 48,
        150..200 => 32,
        200..300 => 16,
        300..500 => 8,
        _ => 4,
    }
}

impl Engine<'_, '_> {
    pub fn guards_against_breath(&self, deed: &Deed, slot: u8) -> Option<u8> {
        self.state.sides[side_of(slot)]
            .interceptor
            .filter(|_| blows(&deed.skill))
    }

    pub fn interceptor_for(&self, deed: &Deed, slot: u8) -> Option<u8> {
        self.guards_against_breath(deed, slot)
            .filter(|&guard| self.is_up(guard) && !self.fighter(guard).is_dazed())
    }

    pub fn is_blown_back(&self, deed: &Deed, slot: u8) -> bool {
        blows(&deed.skill) && self.state.sides[side_of(slot)].headwind
    }

    pub fn is_countered(&self, deed: &Deed, slot: u8) -> bool {
        deed.skill.has(Flags::COUNTERED)
            && self.has(slot, Effect::PhysicalCounter)
            && deed.seen(slot).landed
            && !deed.missed
    }

    pub fn is_mirrored(&self, deed: &Deed, slot: u8) -> bool {
        deed.skill.has(Flags::SPELL)
            && deed.skill.has(Flags::MIRRORED)
            && self.has(slot, Effect::SpellMirror)
    }

    fn is_deflected(&self, deed: &Deed, slot: u8) -> bool {
        self.interceptor_for(deed, slot).is_some()
            || self.is_blown_back(deed, slot)
            || self.is_countered(deed, slot)
            || self.is_mirrored(deed, slot)
    }

    pub fn screen(&mut self, deed: &mut Deed) -> Result<Screen, SimError> {
        if self.is_stopped_by(deed, Flags::WARDED, Effect::ActionWard, Marks::WARD_HIT)?
            || self.is_stopped_by(deed, Flags::SHROUDED, Effect::Shroud, Marks::SHROUD_HIT)?
        {
            return Ok(Screen::Blocked);
        }
        if self.misses_blindly(deed) {
            self.abort(deed);
            self.miss(deed.target, MissCause::Blindness)?;
            return Ok(Screen::Blinded);
        }
        if self.is_dodged(deed) {
            self.abort(deed);
            self.miss(deed.target, MissCause::Evaded)?;
            return Ok(Screen::Blocked);
        }
        Ok(Screen::Clear)
    }

    fn abort(&mut self, deed: &mut Deed) {
        self.fighter_mut(deed.actor).marks.clear(Marks::CRITICAL);
        deed.missed = true;
    }

    fn is_stopped_by(
        &mut self,
        deed: &mut Deed,
        flag: u32,
        effect: Effect,
        mark: u8,
    ) -> Result<bool, SimError> {
        if !deed.skill.has(flag) {
            return Ok(false);
        }
        let cause = if effect == Effect::Shroud {
            MissCause::Shrouded
        } else {
            MissCause::Warded
        };
        if deed.is_side_wide() {
            let slots = self.standing_members(side_of(deed.target));
            let mut open = false;
            for slot in slots.iter() {
                if self.is_stopped_at(deed, slot, effect) {
                    self.fighter_mut(slot).marks.set(mark);
                } else {
                    open = true;
                }
            }
            if open {
                return Ok(false);
            }
            for slot in slots.iter() {
                self.miss(slot, cause)?;
            }
        } else {
            let target = deed.target;
            if !self.is_stopped_at(deed, target, effect) {
                return Ok(false);
            }
            self.fighter_mut(target).marks.set(mark);
            if deed.skill.scope == Scope::Each {
                self.advance(deed);
            }
            self.miss(target, cause)?;
        }
        self.fighter_mut(deed.actor).marks.clear(Marks::CRITICAL);
        Ok(true)
    }

    fn is_stopped_at(&self, deed: &Deed, slot: u8, effect: Effect) -> bool {
        self.has(slot, effect)
            && !self.is_deflected(deed, slot)
            && (effect != Effect::Shroud || !self.marked(slot, Marks::WARD_HIT))
    }

    fn swings_group_weapon(&self, deed: &Deed) -> bool {
        deed.skill.id == SKILL_ATTACK && self.wields_group_weapon(deed.actor)
    }

    fn misses_blindly(&mut self, deed: &Deed) -> bool {
        deed.skill.has(Flags::NEEDS_SIGHT)
            && self.has(deed.actor, Effect::Blindness)
            && !self.swings_group_weapon(deed)
            && self.draw() & 7 <= 4
    }

    fn is_dodged(&mut self, deed: &Deed) -> bool {
        let (actor, target) = (self.fighter(deed.actor), self.fighter(deed.target));
        if !deed.skill.has(Flags::DODGED)
            || target.is_dazed()
            || self.swings_group_weapon(deed)
            || actor.marks.has(Marks::CRITICAL)
        {
            return false;
        }
        let gap = i32::from(target.current.agility) - i32::from(actor.current.agility);
        let veiled = target.has(Effect::Dodge);
        let nimble = target.traits.has(Traits::EVASIVE) && !actor.traits.has(Traits::SURE_HIT);
        let odds = if veiled { 2 } else { dodge_odds(gap) };
        let threshold = if nimble && !veiled { 2 } else { 1 };
        self.roll(odds) < threshold
    }

    pub fn arm_critical(&mut self, deed: &Deed) {
        let (actor, skill) = (deed.actor, &deed.skill);
        let stage = self
            .fighter(actor)
            .stages
            .get(crate::state::StatKind::Attack)
            .level;
        if !skill.has(Flags::CRITICAL) || (stage >= 1 && skill.has(Flags::ATTACK_STAGE)) {
            return;
        }
        self.fighter_mut(actor).marks.clear(Marks::CRITICAL);
        let fighter = self.fighter(actor);
        let Some(sides) = critical_odds(fighter.weapon) else {
            return;
        };
        if fighter.has(Effect::CriticalWard) || stage != 0 {
            return;
        }
        let mut threshold = 1;
        if fighter.traits.has(Traits::CRITICAL_MASTER) {
            threshold *= 2;
        }
        if fighter.traits.has(Traits::LAST_STAND) && fighter.hp <= fighter.max_hp >> 2 {
            threshold *= 2;
        }
        if self.roll(sides) < threshold {
            self.fighter_mut(actor).marks.set(Marks::CRITICAL);
        }
    }
}

const fn critical_odds(weapon: u8) -> Option<u32> {
    match weapon {
        96 | 100 => Some(42),
        104 => Some(25),
        109 => Some(32),
        114 => Some(21),
        125..=134 => None,
        _ => Some(64),
    }
}
