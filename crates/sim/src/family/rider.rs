use crate::chance::Lasting;
use crate::deed::Deed;
use crate::effects::{Effect, STAGE_LIMIT};
use crate::engine::{Engine, Step};
use crate::error::SimError;
use crate::family::ailment::Ailment;
use crate::family::stage::stage_lasting;
use crate::report::LogEvent;
use crate::skill::{Skill, WeaponFlags};
use crate::spec::Traits;
use crate::state::StatKind;

const POISONING_SKILL: u8 = 112;
const PARALYSING_SKILL: u8 = 114;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Rider {
    Ailment(Ailment),
    Lowering(StatKind),
    StealGold,
    StealItem,
}

impl Rider {
    pub const fn from_formula(formula: u8) -> Option<Self> {
        Some(match formula {
            100 => Self::Lowering(StatKind::Defense),
            104 => Self::Ailment(Ailment::Stun(1)),
            105 => Self::StealGold,
            107 => Self::Ailment(Ailment::Poison),
            108 => Self::Ailment(Ailment::Venom),
            109 => Self::Ailment(Ailment::Paralysis),
            110 => Self::Ailment(Ailment::Sleep),
            111 => Self::Ailment(Ailment::Confusion),
            112 => Self::Lowering(StatKind::Attack),
            113 => Self::Lowering(StatKind::Agility),
            114 => Self::Lowering(StatKind::Wisdom),
            115 => Self::Ailment(Ailment::BreathSeal),
            116 => Self::Ailment(Ailment::DanceSeal),
            117 => Self::Ailment(Ailment::Blindness(1)),
            _ => return None,
        })
    }

    pub const fn steals(self) -> bool {
        matches!(self, Self::StealGold | Self::StealItem)
    }
}

impl Engine<'_, '_> {
    pub fn ride(&mut self, deed: &Deed, proof: u8) -> Step {
        let Some(rider) = deed.skill.rule.and_then(super::Rule::rider) else {
            return Ok(());
        };
        if !deed.seen(proof).landed || self.fighter(deed.target).is_down() {
            return Ok(());
        }
        match rider {
            Rider::Ailment(ailment) => self.ride_ailment(&deed.skill, deed.target, ailment),
            Rider::Lowering(stat) => self.ride_stage(&deed.skill, deed.target, stat),
            Rider::StealGold | Rider::StealItem => Ok(()),
        }
    }

    fn admits_rider(&self, target: u8, ailment: Ailment) -> bool {
        let fighter = self.fighter(target);
        match ailment {
            Ailment::Poison => !fighter.has(Effect::Poison),
            Ailment::Venom => fighter.effects.level(Effect::Poison) < 2,
            Ailment::Paralysis => !fighter.has(Effect::Paralysis),
            Ailment::Sleep => !fighter.has(Effect::Paralysis) && !fighter.has(Effect::Sleep),
            Ailment::Confusion => !fighter.is_dazed(),
            Ailment::Stun(_) => {
                !fighter.is_dazed() && !fighter.has(Effect::Pinned) && !fighter.has(Effect::Stun)
            }
            other => !fighter.has(other.effect()),
        }
    }

    fn ride_ailment(&mut self, skill: &Skill, target: u8, ailment: Ailment) -> Step {
        if !self.admits_rider(target, ailment) || !self.succeeds(skill, target) {
            return Ok(());
        }
        if matches!(ailment, Ailment::Blindness(_)) && self.has(target, Effect::Sleep) {
            return Ok(());
        }
        let turns = ailment.lasting().map_or(0, |kind| self.lasting(kind));
        self.gain(target, ailment.effect(), ailment.level(), turns)?;
        match ailment {
            Ailment::Sleep | Ailment::Paralysis => self.numb(target, ailment),
            Ailment::Confusion => self.disarm(target),
            Ailment::Stun(_) => self.freeze(target),
            _ => Ok(()),
        }
    }

    fn ride_stage(&mut self, skill: &Skill, target: u8, stat: StatKind) -> Step {
        let level = self.fighter(target).stages.get(stat).level;
        if self.at_floor(target, stat) || level <= -STAGE_LIMIT || !self.succeeds(skill, target) {
            return Ok(());
        }
        let (level, turns) = match level {
            STAGE_LIMIT => (0, 0),
            -1 => (-STAGE_LIMIT, self.rider_turns(stat)),
            other => (other - 2, self.rider_turns(stat)),
        };
        let fighter = self.fighter_mut(target);
        fighter.stages.set(stat, level, turns);
        fighter.refresh(stat);
        self.log.push(LogEvent::StageChanged {
            target,
            stat,
            level,
        })
    }

    fn rider_turns(&mut self, stat: StatKind) -> u8 {
        let kind: Lasting = stage_lasting(stat);
        self.lasting(kind) + u8::from(stat != StatKind::Defense)
    }

    pub fn ride_attack_traits(&mut self, deed: &Deed) -> Result<(), SimError> {
        let (actor, target) = (deed.actor, deed.target);
        for (needed, skill_id, ailment) in [
            (Traits::POISON_ATTACK, POISONING_SKILL, Ailment::Poison),
            (
                Traits::PARALYSIS_ATTACK,
                PARALYSING_SKILL,
                Ailment::Paralysis,
            ),
        ] {
            if deed.seen(target).landed
                && !self.fighter(target).is_down()
                && deed.skill.weapon_has(WeaponFlags::ACTIVE)
                && self.fighter(actor).traits.has(needed)
            {
                let skill = self.rules.skill(skill_id)?;
                self.ride_ailment(&skill, target, ailment)?;
            }
        }
        Ok(())
    }
}
