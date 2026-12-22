use crate::effects::Effect;
use crate::engine::Engine;
use crate::error::SimError;
use crate::estimate::Edge;
use crate::fighter::Fighter;
use crate::gate::{can_afford, mp_cost};
use crate::rules::SKILL_ATTACK;
use crate::skill::Skill;
use crate::spec::Traits;

const SLIP_CHANCE: u32 = 10;
const HARDY_TIER: u8 = 5;
const AGILITY_GAP: i32 = 50;
const HEAVY_SKILLS: [u8; 15] = [3, 4, 7, 8, 11, 12, 15, 16, 19, 20, 23, 24, 29, 30, 81];

pub(super) struct Query {
    pub slot: u8,
    pub skill: Skill,
    pub tactic: u8,
    pub careless: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Condition {
    Always,
    Never,
    FirstTurn,
    Allowed,
    CannotPay,
    Sealed(Effect),
    Holds(Effect),
    Tense,
    Weakened,
    OthersParalysed,
    OutperformsAttack,
    EvenDefense,
    Alone,
    AloneAgainstMany,
    FoeAnswers(Effect, u8),
    AlliesAbove(u16, u16),
    AllyBelow(u16),
    AlliesUnhurt,
    Frail,
    Fragile,
    FoesAll(Effect),
    FoeHas(Effect),
    FoesDazed,
    LastFoeFalls,
    ManyFoes,
    Sturdy,
    Slower,
    MeanTierAbove(i32),
    VulnerableFoe,
    HardyFoe,
    HeavyFoe,
    FrugalTactic,
    Threatened(Edge),
    ManyFoesFall,
    FoeTension(u8, u8),
    Outpaced,
    PoisonLooms,
    MetalFoes,
    OnlyMetalFoes,
    Bargain,
}

impl Condition {
    pub const fn from_id(id: u16) -> Option<Self> {
        Some(match id {
            0 => Self::Always,
            4 | 6 | 277 | 279 => Self::Never,
            5 => Self::FirstTurn,
            8 => Self::Allowed,
            9 => Self::CannotPay,
            11 => Self::Sealed(Effect::SpellSeal),
            12 => Self::Sealed(Effect::DanceSeal),
            13 => Self::Sealed(Effect::BreathSeal),
            14 => Self::Holds(Effect::Blindness),
            21 => Self::Tense,
            23 => Self::OthersParalysed,
            28 => Self::OutperformsAttack,
            29 => Self::EvenDefense,
            39 => Self::Weakened,
            56 => Self::Alone,
            57 => Self::AloneAgainstMany,
            61 => Self::FoeAnswers(Effect::SpellMirror, 2),
            63 => Self::FoeAnswers(Effect::PhysicalCounter, 3),
            101 => Self::AlliesAbove(3, 2),
            103 => Self::AllyBelow(1),
            104 => Self::AllyBelow(2),
            106 => Self::Frail,
            117 => Self::FoesAll(Effect::ActionWard),
            118 => Self::FoesAll(Effect::Shroud),
            119 => Self::FoesAll(Effect::SpellMirror),
            120 => Self::FoeHas(Effect::SpellMirror),
            121 => Self::FoesAll(Effect::PhysicalCounter),
            122 => Self::FoeHas(Effect::PhysicalCounter),
            131 => Self::FoesAll(Effect::Paralysis),
            132 => Self::FoesAll(Effect::Sleep),
            133 => Self::FoesDazed,
            135 => Self::FoesAll(Effect::Stun),
            136 => Self::FoesAll(Effect::Pinned),
            _ => return Self::from_high_id(id),
        })
    }

    const fn from_high_id(id: u16) -> Option<Self> {
        Some(match id {
            161 => Self::LastFoeFalls,
            162 => Self::ManyFoes,
            166 => Self::Fragile,
            171 => Self::Sturdy,
            172 => Self::Slower,
            175 => Self::MeanTierAbove(2),
            176 => Self::MeanTierAbove(4),
            177 => Self::VulnerableFoe,
            179 => Self::HardyFoe,
            184 => Self::HeavyFoe,
            226 => Self::FrugalTactic,
            234 => Self::AlliesUnhurt,
            239 => Self::Threatened(Edge::Low),
            240 => Self::Threatened(Edge::High),
            242 => Self::ManyFoesFall,
            246 => Self::FoeTension(1, 1),
            247 => Self::FoeTension(2, u8::MAX),
            250 => Self::Outpaced,
            278 => Self::PoisonLooms,
            282 => Self::MetalFoes,
            283 => Self::OnlyMetalFoes,
            304 => Self::Bargain,
            _ => return None,
        })
    }

    const fn may_slip(self) -> bool {
        matches!(
            self,
            Self::CannotPay | Self::Sealed(_) | Self::MetalFoes | Self::OnlyMetalFoes
        )
    }
}

fn is_plain_metal(fighter: &Fighter) -> bool {
    fighter.traits.has(Traits::METAL_BODY) && !fighter.has(Effect::WeakenedResistance)
}

fn suffers_soon(fighter: &Fighter) -> bool {
    let dose = match fighter.effects.level(Effect::Poison) {
        0 => return false,
        1 => fighter.max_hp >> 4,
        _ => fighter.max_hp / 6,
    };
    fighter.hp <= dose.max(1) * 2
}

impl Engine<'_, '_> {
    pub(super) fn meets(&mut self, condition: Condition, query: &Query) -> Result<bool, SimError> {
        let slot = query.slot;
        let foes = self.foes_of(slot);
        let holds = match condition {
            Condition::OutperformsAttack => self.outperforms_attack(slot, &query.skill)?,
            Condition::Threatened(edge) => self.threatens_side(slot, edge)?,
            Condition::LastFoeFalls | Condition::ManyFoesFall => {
                let attack = self.rules.skill(SKILL_ATTACK)?;
                let alone = foes.as_slice().len() == 1;
                if condition == Condition::ManyFoesFall {
                    self.felled_by(slot, &attack, foes)? > 1
                } else {
                    alone && self.felled_by(slot, &attack, foes)? == 1
                }
            }
            Condition::Bargain => self.fells_any(slot, &query.skill, foes)?,
            _ => {
                self.is_so(condition, query)
                    || self.concerns_allies(condition, slot)
                    || self.concerns_foes(condition, query)
            }
        };
        let slips = holds && condition.may_slip() && query.careless && self.roll(100) < SLIP_CHANCE;
        Ok(holds && !slips)
    }

    fn is_so(&self, condition: Condition, query: &Query) -> bool {
        let fighter = self.fighter(query.slot);
        match condition {
            Condition::Always => true,
            Condition::FirstTurn => self.state.turn == 0,
            Condition::Allowed => !query.skill.is_reserved() && !self.uses_enemy_column(query.slot),
            Condition::CannotPay => !can_afford(fighter, mp_cost(fighter, &query.skill)),
            Condition::Sealed(effect) | Condition::Holds(effect) => fighter.has(effect),
            Condition::Tense => fighter.tension != 0,
            Condition::Weakened => fighter.hp <= fighter.max_hp >> 2,
            Condition::FrugalTactic => query.tactic == 3,
            _ => false,
        }
    }

    fn concerns_allies(&self, condition: Condition, slot: u8) -> bool {
        let (allies, others) = (self.allies_of(slot), self.others_of(slot));
        match condition {
            Condition::OthersParalysed => {
                !others.as_slice().is_empty()
                    && self.all(others, |ally| ally.has(Effect::Paralysis))
            }
            Condition::Alone => others.as_slice().is_empty(),
            Condition::AloneAgainstMany => {
                others.as_slice().is_empty() && self.foes_of(slot).as_slice().len() > 1
            }
            Condition::AlliesAbove(numerator, shift) => self.all(allies, |ally| {
                u32::from(ally.hp) > (u32::from(ally.max_hp) * u32::from(numerator)) >> shift
            }),
            Condition::AllyBelow(shift) => self.any(allies, |ally| ally.hp <= ally.max_hp >> shift),
            Condition::AlliesUnhurt => self.all(allies, |ally| ally.hp >= ally.max_hp),
            Condition::PoisonLooms => self.any(allies, suffers_soon),
            _ => false,
        }
    }

    fn concerns_foes(&self, condition: Condition, query: &Query) -> bool {
        let foes = self.foes_of(query.slot);
        let element = query.skill.element;
        match condition {
            Condition::FoesAll(effect) => self.all(foes, |foe| foe.has(effect)),
            Condition::FoeHas(effect) => self.any(foes, |foe| foe.has(effect)),
            Condition::FoesDazed => self.all(foes, |foe| {
                foe.has(Effect::Sleep) || foe.has(Effect::Paralysis)
            }),
            Condition::FoeAnswers(effect, tier) => {
                self.any(foes, |foe| foe.has(effect))
                    && self.fighter(query.slot).resistance(element) < tier
            }
            Condition::ManyFoes => foes.as_slice().len() > 1,
            Condition::MeanTierAbove(tier) => {
                self.mean_of(foes, |foe| i32::from(foe.resistance(element))) > tier
            }
            Condition::VulnerableFoe => self.any(foes, |foe| foe.resistance(element) == 0),
            Condition::HardyFoe => self.any(foes, |foe| foe.resistance(element) >= HARDY_TIER),
            Condition::HeavyFoe => self.any(foes, |foe| {
                HEAVY_SKILLS.iter().any(|&skill_id| foe.knows(skill_id))
            }),
            Condition::FoeTension(least, most) => {
                self.any(foes, |foe| (least..=most).contains(&foe.tension))
            }
            Condition::MetalFoes => self.tally(foes, is_plain_metal) > 1,
            Condition::OnlyMetalFoes => self.all(foes, is_plain_metal),
            _ => self.compares_sides(condition, query.slot),
        }
    }

    fn compares_sides(&self, condition: Condition, slot: u8) -> bool {
        let (allies, foes) = (self.allies_of(slot), self.foes_of(slot));
        let attack = |fighter: &Fighter| i32::from(fighter.current.attack);
        let defense = |fighter: &Fighter| i32::from(fighter.current.defense);
        let agility = |fighter: &Fighter| i32::from(fighter.current.agility);
        let health = |fighter: &Fighter| i32::from(fighter.hp);
        let overwhelms = |strikers, victims| {
            let blows = self.mean_of(strikers, attack) * 3 - self.mean_of(victims, defense) * 3 / 2;
            self.mean_of(victims, health) <= blows
        };
        match condition {
            Condition::Frail => overwhelms(foes, allies),
            Condition::Fragile => overwhelms(allies, foes),
            Condition::Sturdy => self.mean_of(allies, attack) * 2 <= self.mean_of(foes, defense),
            Condition::Slower => self.mean_of(allies, agility) <= self.mean_of(foes, agility),
            Condition::EvenDefense => {
                let strength = attack(self.fighter(slot));
                let softest = foes
                    .iter()
                    .map(|foe| defense(self.fighter(foe)))
                    .min()
                    .unwrap_or(0);
                (softest >> 1..=softest * 2).contains(&strength)
            }
            Condition::Outpaced => {
                let pace =
                    |slots: crate::engine::Slots| slots.iter().map(|id| agility(self.fighter(id)));
                let slowest = pace(allies).min().unwrap_or(0);
                pace(foes).max().unwrap_or(0) - slowest >= AGILITY_GAP
            }
            _ => false,
        }
    }
}
