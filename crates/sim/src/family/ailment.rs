use crate::chance::Lasting;
use crate::deed::{Deed, Deflector};
use crate::effects::Effect;
use crate::engine::{Engine, Step};
use crate::family::Flow;
use crate::report::LossCause;
use crate::state::{StatKind, side_of};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Ailment {
    Poison,
    Venom,
    Sleep,
    Paralysis,
    Confusion,
    Blindness(u8),
    SpellSeal,
    DanceSeal,
    BreathSeal,
    Weakness(u8),
    Stun(u8),
    Pin,
}

const GUARDS: [Effect; 4] = [
    Effect::Guard,
    Effect::PhysicalCounter,
    Effect::Bulwark,
    Effect::PreparedRevival,
];
const STANCES: [Effect; 3] = [Effect::Exposed, Effect::DeepBreath, Effect::Dodge];
const HOLDS: [Effect; 2] = [Effect::Stun, Effect::Pinned];

impl Ailment {
    pub const fn from_formula(formula: u8) -> Option<Self> {
        Some(match formula {
            57 => Self::Blindness(1),
            155 => Self::Blindness(2),
            156 => Self::Blindness(3),
            58 | 59 | 147 => Self::Sleep,
            61 | 62 => Self::SpellSeal,
            64 | 65 | 151 => Self::Confusion,
            79 => Self::Weakness(1),
            157 => Self::Weakness(2),
            148 => Self::Paralysis,
            149 => Self::Poison,
            150 => Self::Venom,
            153 => Self::Stun(2),
            163 => Self::Pin,
            164 => Self::Stun(3),
            165 => Self::DanceSeal,
            166 => Self::BreathSeal,
            _ => return None,
        })
    }

    pub const fn effect(self) -> Effect {
        match self {
            Self::Poison | Self::Venom => Effect::Poison,
            Self::Sleep => Effect::Sleep,
            Self::Paralysis => Effect::Paralysis,
            Self::Confusion => Effect::Confusion,
            Self::Blindness(_) => Effect::Blindness,
            Self::SpellSeal => Effect::SpellSeal,
            Self::DanceSeal => Effect::DanceSeal,
            Self::BreathSeal => Effect::BreathSeal,
            Self::Weakness(_) => Effect::WeakenedResistance,
            Self::Stun(_) => Effect::Stun,
            Self::Pin => Effect::Pinned,
        }
    }

    pub const fn level(self) -> u8 {
        match self {
            Self::Venom => 2,
            Self::Blindness(level) | Self::Weakness(level) | Self::Stun(level) => level,
            _ => 1,
        }
    }

    pub const fn lasting(self) -> Option<Lasting> {
        match self {
            Self::Sleep => Some(Lasting::DROWSY),
            Self::Paralysis => Some(Lasting::NUMB),
            Self::Confusion | Self::Blindness(_) => Some(Lasting::BRIEF),
            Self::SpellSeal | Self::DanceSeal | Self::BreathSeal | Self::Weakness(_) => {
                Some(Lasting::LONG)
            }
            Self::Poison | Self::Venom | Self::Stun(_) | Self::Pin => None,
        }
    }
}

impl Engine<'_, '_> {
    fn is_open_to(&self, target: u8, ailment: Ailment) -> bool {
        let fighter = self.fighter(target);
        match ailment {
            Ailment::Poison => !fighter.has(Effect::Poison),
            Ailment::Venom => fighter.effects.level(Effect::Poison) < 2,
            Ailment::Sleep | Ailment::Paralysis => !fighter.has(Effect::Paralysis),
            Ailment::Confusion => {
                !fighter.is_down() && !fighter.has(Effect::Paralysis) && !fighter.has(Effect::Sleep)
            }
            Ailment::DanceSeal | Ailment::BreathSeal => !fighter.is_down(),
            Ailment::Pin => !fighter.is_down() && !fighter.is_dazed(),
            Ailment::Stun(_) => {
                !fighter.is_down() && !fighter.is_dazed() && !fighter.has(Effect::Pinned)
            }
            Ailment::Blindness(_) | Ailment::SpellSeal | Ailment::Weakness(_) => true,
        }
    }

    fn contracts(&mut self, deed: &Deed, target: u8, ailment: Ailment) -> bool {
        if !self.is_open_to(target, ailment) || !self.succeeds(&deed.skill, target) {
            return false;
        }
        !matches!(ailment, Ailment::Blindness(_)) || !self.has(target, Effect::Sleep)
    }

    pub fn afflict(&mut self, deed: &mut Deed, ailment: Ailment) -> Flow {
        let target = deed.target;
        let judge = self.interceptor_for(deed, target).unwrap_or(target);
        let landed = self.contracts(deed, judge, ailment);
        deed.hit(target).landed = landed;
        Flow::Resolve
    }

    pub fn mirror_ailment(&mut self, deed: &mut Deed, ailment: Ailment) {
        let (actor, target) = (deed.actor, deed.target);
        deed.hit(actor).refuse();
        let landed = self.contracts(deed, target, ailment);
        deed.hit(actor).landed = landed;
    }

    pub fn apply_ailment(&mut self, deed: &mut Deed, ailment: Ailment) -> Step {
        let target = deed.target;
        let hit = deed.seen(target);
        if hit.turned || !hit.landed {
            return Ok(());
        }
        let victim = self.interceptor_for(deed, target);
        if victim.is_some() {
            deed.deflector = Deflector::Interceptor;
            deed.next = None;
        }
        self.settle_ailment(deed, ailment, target, victim.unwrap_or(target))
    }

    pub fn settle_ailment(&mut self, deed: &Deed, ailment: Ailment, proof: u8, victim: u8) -> Step {
        if !deed.seen(proof).landed {
            return Ok(());
        }
        let own = deed.actor == victim;
        if matches!(ailment, Ailment::Weakness(_)) && self.has(victim, Effect::FortifiedResistance)
        {
            return self.lose(victim, Effect::FortifiedResistance, LossCause::Dispelled);
        }
        let turns = match ailment.lasting() {
            Some(kind) => {
                self.lasting(kind) + u8::from(own && matches!(ailment, Ailment::Weakness(_)))
            }
            None => 0,
        };
        self.gain(victim, ailment.effect(), ailment.level(), turns)?;
        self.break_stances(victim, ailment)
    }

    fn break_stances(&mut self, victim: u8, ailment: Ailment) -> Step {
        const REPLACED: LossCause = LossCause::Replaced;
        match ailment {
            Ailment::Sleep | Ailment::Paralysis => {
                self.lose(victim, Effect::Confusion, REPLACED)?;
                if ailment == Ailment::Paralysis {
                    self.lose(victim, Effect::Sleep, REPLACED)?;
                }
                self.lose_all(victim, &STANCES, REPLACED)?;
                self.lose_all(victim, &GUARDS, REPLACED)?;
                self.lose(victim, Effect::Memorizing, REPLACED)?;
                self.lose_all(victim, &HOLDS, REPLACED)?;
                self.drop_tension(victim)
            }
            Ailment::Confusion => {
                self.lose_all(victim, &GUARDS, REPLACED)?;
                self.lose(victim, Effect::Memorizing, REPLACED)
            }
            Ailment::DanceSeal => self.lose(victim, Effect::Dodge, REPLACED),
            Ailment::BreathSeal => {
                self.lose(victim, Effect::DeepBreath, REPLACED)?;
                self.dismiss_interceptor(victim)
            }
            Ailment::Stun(_) => self.freeze(victim),
            Ailment::Pin => {
                self.lose(victim, Effect::Stun, REPLACED)?;
                self.freeze(victim)?;
                self.reset_stage(victim, StatKind::Defense)?;
                self.reset_stage(victim, StatKind::Agility)
            }
            _ => Ok(()),
        }
    }

    pub fn freeze(&mut self, victim: u8) -> Step {
        const REPLACED: LossCause = LossCause::Replaced;
        self.lose(victim, Effect::Confusion, REPLACED)?;
        self.lose_all(victim, &STANCES, REPLACED)?;
        self.lose_all(victim, &GUARDS, REPLACED)?;
        self.lose_all(
            victim,
            &[Effect::PreparedHealing, Effect::Memorizing],
            REPLACED,
        )?;
        self.drop_tension(victim)
    }

    pub fn numb(&mut self, victim: u8, ailment: Ailment) -> Step {
        const REPLACED: LossCause = LossCause::Replaced;
        self.lose(victim, Effect::Confusion, REPLACED)?;
        if ailment == Ailment::Paralysis {
            self.lose(victim, Effect::Sleep, REPLACED)?;
        }
        self.lose_all(victim, &STANCES, REPLACED)?;
        self.lose_all(victim, &GUARDS, REPLACED)
    }

    pub fn disarm(&mut self, victim: u8) -> Step {
        self.lose_all(victim, &GUARDS, LossCause::Replaced)
    }

    fn dismiss_interceptor(&mut self, slot: u8) -> Step {
        if self.state.sides[side_of(slot)].interceptor == Some(slot) {
            self.dismiss_side_interceptor(side_of(slot))?;
        }
        Ok(())
    }

    pub fn press_pinned(&mut self, deed: &Deed, proof: u8) -> Step {
        let target = deed.target;
        if self.has(target, Effect::Pinned) && deed.seen(proof).landed {
            self.reset_stage(target, StatKind::Defense)?;
            self.fighter_mut(target).current.defense = 1;
        }
        Ok(())
    }
}
