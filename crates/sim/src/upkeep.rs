use crate::amount::saturate_i16;
use crate::deed::Deed;
use crate::effects::Effect;
use crate::engine::{Engine, Step};
use crate::error::SimError;
use crate::fighter::Marks;
use crate::report::{ChangeSource, LogEvent, LossCause, SideEffect};
use crate::skill::{Flags, Skill, WeaponFlags};
use crate::spec::Traits;
use crate::state::{MAX_SLOTS, StatKind, side_of};

const LAST_CLOCK: usize = 0x20;
const LAST_STAGE: usize = LAST_CLOCK - 1;
const AFTER_POISON: usize = 6;
const AFTER_CONDITIONS: usize = 0x10;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tick {
    Next,
    Restart,
    Stop,
}

struct Upkeep {
    slot: u8,
    skill: Skill,
    target: u8,
    drained: i16,
    clock: usize,
}

impl Engine<'_, '_> {
    pub fn finish(&mut self, slot: u8, deed: Option<&Deed>) -> Step {
        let trail = self.state.trail;
        let mut upkeep = Upkeep {
            slot,
            skill: self.rules.skill(trail.skill)?,
            target: trail.target,
            drained: deed.map_or(0, |deed| deed.seen(trail.target).amount),
            clock: 0,
        };
        self.run_upkeep(&mut upkeep)
    }

    fn run_upkeep(&mut self, upkeep: &mut Upkeep) -> Step {
        while upkeep.clock < LAST_CLOCK {
            for stage in upkeep.clock..LAST_CLOCK {
                match self.upkeep_stage(upkeep, stage)? {
                    Tick::Next => {}
                    Tick::Restart => break,
                    Tick::Stop => return Ok(()),
                }
            }
        }
        Ok(())
    }

    fn upkeep_stage(&mut self, upkeep: &mut Upkeep, stage: usize) -> Result<Tick, SimError> {
        let slot = upkeep.slot;
        match stage {
            0 => {
                if !self.is_up(slot) || self.postpones_upkeep(slot, &upkeep.skill) {
                    upkeep.clock = AFTER_CONDITIONS;
                    return Ok(Tick::Restart);
                }
                self.pass(upkeep, Effect::PreparedHealing)?;
                Ok(Tick::Next)
            }
            1 => {
                let expects_more = self.expects_more(slot, &upkeep.skill);
                self.pass(upkeep, Effect::PreparedRevival)?;
                if expects_more {
                    upkeep.clock = AFTER_CONDITIONS;
                }
                Ok(Tick::Restart)
            }
            2 => {
                self.pass(upkeep, Effect::DeepBreath)?;
                Ok(Tick::Next)
            }
            3 => self.suffer_poison(upkeep),
            0x09 => self.pass(upkeep, Effect::SpellSeal),
            0x0A => self.pass(upkeep, Effect::DanceSeal),
            0x0B => self.pass(upkeep, Effect::BreathSeal),
            0x0C => self.pass(upkeep, Effect::Blindness),
            0x0D => self.pass(upkeep, Effect::SpellMirror),
            0x0E => self.release_tension(upkeep),
            0x10 => self.settle_struck_side(upkeep),
            0x11 => self.pass(upkeep, Effect::FortifiedResistance),
            0x12 => self.pass(upkeep, Effect::WeakenedResistance),
            0x13 => self.pass(upkeep, Effect::CriticalWard),
            0x14 => self.pass(upkeep, Effect::BreathBarrier),
            0x17 => self.recover_hp(upkeep),
            0x18 => {
                if self.has(slot, Effect::Shroud) {
                    return Ok(Tick::Next);
                }
                self.pass(upkeep, Effect::Regeneration)
            }
            0x19 => self.recover_mp(upkeep),
            0x1A => self.pass(upkeep, Effect::Dodge),
            0x1B => self.pass_stage(upkeep, StatKind::Attack),
            0x1C => self.pass_stage(upkeep, StatKind::Wisdom),
            0x1D => self.pass_stage(upkeep, StatKind::Defense),
            0x1E => self.pass_stage(upkeep, StatKind::Agility),
            LAST_STAGE => {
                if upkeep.clock == LAST_STAGE {
                    upkeep.clock = LAST_CLOCK;
                }
                Ok(Tick::Restart)
            }
            _ => {
                upkeep.clock += 1;
                Ok(Tick::Next)
            }
        }
    }

    fn pass(&mut self, upkeep: &mut Upkeep, effect: Effect) -> Result<Tick, SimError> {
        upkeep.clock += 1;
        if self.has(upkeep.slot, effect) && self.count_down(upkeep.slot, effect)? {
            return Ok(Tick::Restart);
        }
        Ok(Tick::Next)
    }

    fn pass_stage(&mut self, upkeep: &mut Upkeep, stat: StatKind) -> Result<Tick, SimError> {
        upkeep.clock += 1;
        let stage = self.fighter(upkeep.slot).stages.get(stat);
        if stage.level == 0 {
            return Ok(Tick::Next);
        }
        if stage.turns == 0 {
            self.reset_stage(upkeep.slot, stat)?;
            return Ok(Tick::Restart);
        }
        self.fighter_mut(upkeep.slot)
            .stages
            .set(stat, stage.level, stage.turns - 1);
        Ok(Tick::Next)
    }

    fn suffer_poison(&mut self, upkeep: &mut Upkeep) -> Result<Tick, SimError> {
        let slot = upkeep.slot;
        upkeep.clock = AFTER_POISON;
        let level = self.fighter(slot).effects.level(Effect::Poison);
        if level == 0 || self.has(slot, Effect::Shroud) {
            return Ok(Tick::Restart);
        }
        let (shift, source) = if level == 1 {
            (4, ChangeSource::Poison)
        } else {
            (3, ChangeSource::Envenom)
        };
        let dose = (self.fighter(slot).max_hp >> shift).max(1);
        self.wound(slot, saturate_i16(i32::from(dose)), source, false)?;
        self.drop_if_spent(slot)?;
        Ok(if self.is_up(slot) {
            Tick::Restart
        } else {
            Tick::Stop
        })
    }

    fn release_tension(&mut self, upkeep: &mut Upkeep) -> Result<Tick, SimError> {
        upkeep.clock += 1;
        let fighter = self.fighter(upkeep.slot);
        let spent = !fighter.marks.has(Marks::CRITICAL) || fighter.marks.has(Marks::TENSION_SPENT);
        if upkeep.skill.uses_tension && fighter.is_up() && fighter.tension != 0 && spent {
            self.drop_tension(upkeep.slot)?;
            return Ok(Tick::Restart);
        }
        Ok(Tick::Next)
    }

    fn settle_struck_side(&mut self, upkeep: &mut Upkeep) -> Result<Tick, SimError> {
        for slot in self.standing_members(side_of(upkeep.target)).iter() {
            if upkeep.skill.uses_tension && self.marked(slot, Marks::TENSION_SPENT) {
                self.drop_tension(slot)?;
            }
            if self.marked(slot, Marks::WARD_HIT) {
                self.fighter_mut(slot).marks.clear(Marks::WARD_HIT);
                self.lose(slot, Effect::ActionWard, LossCause::Consumed)?;
            }
        }
        if !self.is_up(upkeep.slot) || self.postpones_upkeep(upkeep.slot, &upkeep.skill) {
            return Ok(Tick::Stop);
        }
        upkeep.clock += 1;
        Ok(Tick::Next)
    }

    fn recover_hp(&mut self, upkeep: &mut Upkeep) -> Result<Tick, SimError> {
        let slot = upkeep.slot;
        if self.has(slot, Effect::Shroud) {
            return Ok(Tick::Next);
        }
        upkeep.clock += 1;
        let fighter = self.fighter(slot);
        let tenth = i32::from(fighter.max_hp / 10).max(1);
        let mut amount = 0;
        let mut source = ChangeSource::Trait;
        if fighter.has(Effect::Regeneration) {
            amount += tenth;
            source = ChangeSource::Regeneration;
        }
        if fighter.traits.has(Traits::HP_RECOVERY) {
            amount += tenth;
        }
        amount += drained_by_weapon(fighter.weapon, upkeep);
        let missing = fighter.missing_hp();
        if amount <= 0 || missing == 0 {
            return Ok(Tick::Next);
        }
        self.restore(slot, saturate_i16(amount.min(missing)), source)?;
        Ok(Tick::Restart)
    }

    fn recover_mp(&mut self, upkeep: &mut Upkeep) -> Result<Tick, SimError> {
        let slot = upkeep.slot;
        upkeep.clock += 1;
        let fighter = self.fighter(slot);
        let missing = fighter.missing_mp();
        if self.has(slot, Effect::Shroud)
            || !fighter.traits.has(Traits::MP_RECOVERY)
            || missing == 0
        {
            return Ok(Tick::Next);
        }
        let tenth = i32::from(fighter.max_mp / 10).max(1);
        self.shift_mp(slot, saturate_i16(tenth.min(missing)), ChangeSource::Trait)?;
        Ok(Tick::Restart)
    }

    pub fn end_round(&mut self) -> Step {
        for (index, side) in self.state.sides.iter_mut().enumerate() {
            let sealed = core::mem::take(&mut side.sealed);
            let guarded = side.interceptor.take().is_some();
            for (active, effect) in [
                (sealed, SideEffect::Seal),
                (guarded, SideEffect::Interceptor),
            ] {
                if active {
                    self.log.push(LogEvent::SideEffectChanged {
                        side: u8::from(index != 0),
                        effect,
                        active: false,
                    })?;
                }
            }
        }
        for slot in (0u8..).take(MAX_SLOTS) {
            self.fighter_mut(slot).marks.clear(Marks::CRITICAL);
            for effect in [
                Effect::Guard,
                Effect::PhysicalCounter,
                Effect::Bulwark,
                Effect::Exposed,
                Effect::Memorizing,
                Effect::Shroud,
            ] {
                self.lose(slot, effect, LossCause::TurnEnd)?;
            }
        }
        Ok(())
    }
}

fn drained_by_weapon(weapon: u8, upkeep: &Upkeep) -> i32 {
    let skill = &upkeep.skill;
    if !skill.has(Flags::PHYSICAL)
        || !skill.weapon_has(WeaponFlags::ACTIVE)
        || !skill.weapon_has(WeaponFlags::DRAIN)
    {
        return 0;
    }
    let dealt = i32::from(upkeep.drained);
    let share = match weapon {
        119 => dealt >> 3,
        124 => dealt >> 1,
        _ => return 0,
    };
    if dealt > 1 { share.max(1) } else { share }
}
