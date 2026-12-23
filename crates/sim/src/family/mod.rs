pub(crate) mod ailment;
pub(crate) mod cure;
pub(crate) mod death;
pub(crate) mod dispel;
pub(crate) mod focus;
pub(crate) mod gamble;
pub(crate) mod healing;
pub(crate) mod item;
pub(crate) mod level;
pub(crate) mod mana;
pub(crate) mod physical;
pub(crate) mod power;
pub(crate) mod protection;
pub(crate) mod revival;
pub(crate) mod rider;
pub(crate) mod stage;
pub(crate) mod unique;

use ailment::Ailment;
use cure::Cure;
use death::Doom;
use dispel::Dispel;
use gamble::Gamble;
use healing::Healing;
use level::LevelForce;
use mana::Mana;
use physical::Blow;
use power::Force;
use protection::Protection;
use revival::Revival;
use rider::Rider;
use stage::StageShift;
use unique::Special;

use crate::deed::Deed;
use crate::engine::{Engine, Step};
use crate::error::SimError;
use crate::skill::Scope;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Flow {
    Resolve,
    Settled,
    Finished,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Rule {
    Idle,
    Physical(Blow),
    Sweep,
    Gamble(Gamble),
    Power(Force),
    Level(LevelForce),
    Death(Doom),
    Healing(Healing),
    Mana(Mana),
    Revival(Revival),
    Cure(Cure),
    Stage(StageShift),
    Ailment(Ailment),
    Protection(Protection),
    Dispel(Dispel),
    Focus(u8),
    Special(Special),
}

impl Rule {
    pub fn from_formula(formula: u8) -> Option<Self> {
        Some(match formula {
            0..=1 | 94..=97 | 100 | 104..=117 | 80..=93 | 103 | 144 | 174 => {
                return Self::physical_or_guard(formula);
            }
            2..=25 | 69..=76 | 118..=129 => Self::Power(Force::from_formula(formula)),
            26..=28 => Self::Death(Doom::from_formula(formula)),
            29..=33 => Self::Healing(Healing::from_formula(formula)),
            34 | 35 | 60 | 152 => Self::Mana(Mana::from_formula(formula)),
            36..=38 | 189 => Self::Revival(Revival::from_formula(formula)),
            39 | 40 => Self::Cure(Cure::from_formula(formula)),
            77 | 98 | 99 | 130..=141 => Self::Level(LevelForce::from_formula(formula)),
            101 | 102 | 145 | 146 => Self::Gamble(Gamble::from_formula(formula)),
            158 | 160 | 161 => Self::Dispel(Dispel::from_formula(formula)),
            177 => Self::Focus(1),
            178 => Self::Focus(2),
            179 => Self::Focus(4),
            180..=188 | 206 | 207 => Self::Idle,
            _ => return Self::condition(formula),
        })
    }

    fn physical_or_guard(formula: u8) -> Option<Self> {
        Some(match formula {
            1 => Self::Protection(Protection::Guard),
            97 => Self::Sweep,
            _ => Self::Physical(Blow::from_formula(formula)?),
        })
    }

    fn condition(formula: u8) -> Option<Self> {
        StageShift::from_formula(formula)
            .map(Self::Stage)
            .or_else(|| Ailment::from_formula(formula).map(Self::Ailment))
            .or_else(|| Protection::from_formula(formula).map(Self::Protection))
            .or_else(|| Special::from_formula(formula).map(Self::Special))
    }

    pub const fn swept(self) -> Self {
        match self {
            Self::Physical(_) => Self::Sweep,
            other => other,
        }
    }

    pub const fn rider(self) -> Option<Rider> {
        match self {
            Self::Physical(blow) => blow.rider,
            _ => None,
        }
    }

    pub const fn hunted_family(self) -> Option<u8> {
        match self {
            Self::Physical(blow) => blow.hunted_family,
            _ => None,
        }
    }

    pub const fn walks_side(self) -> bool {
        matches!(self, Self::Ailment(Ailment::Weakness(_)))
    }

    pub const fn can_fail(self) -> bool {
        matches!(
            self,
            Self::Death(_) | Self::Ailment(_) | Self::Stage(_) | Self::Mana(_) | Self::Revival(_)
        )
    }

    pub const fn judges_targets(self) -> bool {
        !matches!(
            self,
            Self::Idle | Self::Protection(_) | Self::Special(_) | Self::Focus(_)
        )
    }
}

impl Engine<'_, '_> {
    pub fn compute(&mut self, deed: &mut Deed) -> Result<Flow, SimError> {
        let Some(rule) = deed.skill.rule else {
            return Err(SimError::InvalidTokugi {
                tokugi_id: deed.skill.id,
            });
        };
        let flow = match rule {
            Rule::Idle => Flow::Finished,
            Rule::Physical(blow) => self.strike(deed, blow)?,
            Rule::Sweep => self.sweep(deed)?,
            Rule::Gamble(gamble) => self.gamble(deed, gamble)?,
            Rule::Power(force) => self.unleash(deed, force),
            Rule::Level(force) => self.unleash_by_level(deed, force),
            Rule::Death(doom) => self.doom(deed, doom),
            Rule::Healing(healing) => self.heal(deed, healing),
            Rule::Mana(mana) => self.move_mana(deed, mana),
            Rule::Revival(revival) => return Ok(self.revive(deed, revival)),
            Rule::Cure(cure) => self.examine(deed, cure),
            Rule::Stage(shift) => self.shift_stage(deed, shift),
            Rule::Ailment(ailment) => self.afflict(deed, ailment),
            Rule::Protection(protection) => self.protect(deed, protection)?,
            Rule::Dispel(dispel) => self.dispel(deed, dispel)?,
            Rule::Focus(levels) => self.focus(deed, levels),
            Rule::Special(special) => self.perform_special(deed, special)?,
        };
        if deed.skill.scope == Scope::Each || rule.walks_side() {
            self.advance(deed);
        }
        Ok(flow)
    }

    pub fn apply(&mut self, deed: &mut Deed) -> Step {
        match deed.skill.rule {
            Some(Rule::Mana(_)) => self.apply_mana(deed),
            Some(Rule::Cure(cure)) => self.apply_cure(deed, cure),
            Some(Rule::Stage(shift)) => self.apply_stage(deed, shift),
            Some(Rule::Ailment(ailment)) => self.apply_ailment(deed, ailment),
            Some(Rule::Protection(protection)) => self.apply_protection(deed, protection),
            Some(Rule::Dispel(dispel)) => self.apply_dispel(deed, dispel),
            Some(Rule::Focus(_)) => self.apply_focus(deed),
            _ => self.apply_vitality(deed),
        }
    }

    pub fn mirror(&mut self, deed: &mut Deed) -> Step {
        match deed.skill.rule {
            Some(Rule::Physical(blow)) => return self.mirror_strike(deed, blow),
            Some(Rule::Gamble(gamble)) => return self.mirror_gamble(deed, gamble),
            Some(Rule::Sweep) => self.mirror_sweep(deed),
            Some(Rule::Power(force)) => self.mirror_unleash(deed, force),
            Some(Rule::Level(force)) => self.mirror_level(deed, force),
            Some(Rule::Death(doom)) => self.mirror_doom(deed, doom),
            Some(Rule::Healing(healing)) => self.mirror_heal(deed, healing),
            Some(Rule::Mana(mana)) => self.mirror_mana(deed, mana),
            Some(Rule::Revival(revival)) => self.mirror_revive(deed, revival),
            Some(Rule::Cure(cure)) => self.mirror_cure(deed, cure),
            Some(Rule::Stage(shift)) => self.mirror_stage(deed, shift),
            Some(Rule::Ailment(ailment)) => self.mirror_ailment(deed, ailment),
            Some(Rule::Protection(protection)) => self.mirror_protection(deed, protection),
            _ => {}
        }
        Ok(())
    }

    pub fn apply_mirrored(&mut self, deed: &mut Deed) -> Step {
        let proof = deed.actor;
        match deed.skill.rule {
            Some(Rule::Mana(_)) => self.settle_mirrored_mana(deed),
            Some(Rule::Stage(shift)) if deed.seen(proof).turned => {
                self.settle_stage(deed, shift, proof)
            }
            Some(Rule::Ailment(ailment)) if deed.seen(proof).turned => {
                self.settle_ailment(deed, ailment, proof, deed.target)
            }
            Some(Rule::Protection(protection))
                if deed.seen(proof).turned && protection.survives_return() =>
            {
                self.settle_protection(deed, protection, proof)
            }
            Some(Rule::Cure(cure)) if deed.seen(proof).turned => {
                self.settle_cure(deed, cure, proof)
            }
            Some(Rule::Cure(_) | Rule::Stage(_) | Rule::Ailment(_) | Rule::Protection(_)) => Ok(()),
            _ => self.settle_mirrored_vitality(deed),
        }
    }
}
