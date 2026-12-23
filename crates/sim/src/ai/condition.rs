use super::fact::{Fact, Share};
use crate::effects::Effect;
use crate::engine::{Engine, Slots};
use crate::error::SimError;
use crate::estimate::Edge;
use crate::family::Rule;
use crate::family::revival::Revival;
use crate::family::unique::Special;
use crate::gate::{can_afford, mp_cost};
use crate::gauge::Gauge;
use crate::rules::SKILL_ATTACK;
use crate::skill::Skill;
use crate::state::{BattleMode, side_of};

const SLIP_CHANCE: u32 = 10;
const BREATH_ELEMENTS: [u8; 2] = [11, 12];
const RESISTED_ELEMENTS: core::ops::RangeInclusive<u8> = 1..=30;
const BREATH_SKILLS: core::ops::RangeInclusive<u8> = 72..=79;
const BREATHLESS_SKILLS: [u8; 12] = [75, 79, 102, 103, 125, 128, 131, 134, 137, 140, 143, 146];
const SPENT_MANA: u16 = 20;
const MARTYR_ELEMENT: u8 = 13;
const STRONGEST_BLOW: i32 = 9_999;

pub(super) struct Query {
    pub slot: u8,
    pub skill: Skill,
    pub tactic: u8,
    pub careless: bool,
    pub acting: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Camp {
    Allies,
    Others,
    Foes,
    Members,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SideShield {
    Headwind,
    Interceptor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Condition {
    Always,
    Never,
    Slip(&'static Self),
    Both(&'static Self, &'static Self),
    Own(Fact),
    Some(Camp, &'static [Fact]),
    NoOne(Camp, &'static [Fact]),
    All(Camp, &'static [Fact]),
    Every(Camp, &'static [Fact]),
    MoreThan(usize, Camp, &'static [Fact]),
    Exactly(usize, Camp, &'static [Fact]),
    MeanTier {
        element: Option<u8>,
        above: i32,
        among: &'static [Fact],
    },
    MeanIsOne(Gauge),
    AlliesResistBreaths,
    FoesResistBreaths,
    AlliesLackResistances,
    FoesResist,
    StagesOutOfReach,
    Allowed,
    Acting,
    TiresOfTwoActions,
    CannotPay,
    ModeIs(&'static [BattleMode]),
    Scripted,
    TacticIs(u8),
    OwnHeadwind,
    FoesOnly(SideShield),
    OutperformsAttack,
    EvenDefense,
    EvenDefenseOfAnAlly,
    Frail,
    Fragile,
    Outpaced(i32),
    Sturdy,
    Slower,
    HitHard,
    StrikeHard,
    Threatened(Edge),
    Doomed(Edge),
    Fells(usize),
    WithinBlows(i32),
    SwiftKill,
    MartyrAmongVulnerable,
    BreathlessCaster,
    HealsTooLittle,
    KeepsManaForBreath,
    Bargain,
}

impl Engine<'_, '_> {
    pub(super) fn meets(&mut self, condition: Condition, query: &Query) -> Result<bool, SimError> {
        let foes = self.foes_of(query.slot);
        Ok(match condition {
            Condition::Slip(plain) => {
                self.meets(*plain, query)? && !(query.careless && self.roll(100) < SLIP_CHANCE)
            }
            Condition::Both(first, second) => {
                self.meets(*first, query)? && self.meets(*second, query)?
            }
            Condition::OutperformsAttack => self.outperforms_attack(query.slot, &query.skill)?,
            Condition::Threatened(edge) => {
                let start = if edge == Edge::Low { STRONGEST_BLOW } else { 0 };
                self.worst_blow(query.slot, edge, start)?
                    .is_some_and(|(ally, amount)| {
                        let fighter = self.fighter(ally);
                        let left = i32::from(fighter.hp) - amount;
                        left <= Share::Quarter.of(fighter.max_hp) || left <= amount
                    })
            }
            Condition::Doomed(edge) => {
                let worst = self.worst_blow(query.slot, edge, STRONGEST_BLOW)?;
                worst.is_some_and(|(ally, amount)| amount >= i32::from(self.fighter(ally).hp))
            }
            Condition::Fells(count) => {
                let attack = self.rules.skill(SKILL_ATTACK)?;
                self.felled_by(query.slot, &attack, foes)? > count
            }
            Condition::Bargain => self.fells_any(query.slot, &query.skill, foes)?,
            Condition::WithinBlows(percent) => self.is_within_blows(query.slot, foes, percent)?,
            Condition::SwiftKill => self.kills_swiftly(query.slot, foes)?,
            Condition::HealsTooLittle => self.heals_too_little(query)?,
            Condition::BreathlessCaster => self.has_breathless_caster(query.slot),
            Condition::KeepsManaForBreath => self.keeps_mana_for_breath(query)?,
            _ => self.counts(condition, query) || self.compares(condition, query),
        })
    }

    fn camp_of(&self, camp: Camp, slot: u8) -> Slots {
        match camp {
            Camp::Allies => self.allies_of(slot),
            Camp::Others => self.others_of(slot),
            Camp::Foes => self.foes_of(slot),
            Camp::Members => self.side_members(side_of(slot)),
        }
    }

    fn counts(&self, condition: Condition, query: &Query) -> bool {
        let tally = |camp, facts: &[Fact]| {
            let members = self.camp_of(camp, query.slot);
            let fitting = members
                .iter()
                .filter(|&slot| self.satisfies(slot, facts, query))
                .count();
            (fitting, members.as_slice().len())
        };
        match condition {
            Condition::Some(camp, facts) => tally(camp, facts).0 != 0,
            Condition::NoOne(camp, facts) => tally(camp, facts).0 == 0,
            Condition::All(camp, facts) => {
                let (fitting, total) = tally(camp, facts);
                fitting == total
            }
            Condition::Every(camp, facts) => {
                let (fitting, total) = tally(camp, facts);
                fitting == total && total != 0
            }
            Condition::MoreThan(count, camp, facts) => tally(camp, facts).0 > count,
            Condition::Exactly(count, camp, facts) => tally(camp, facts).0 == count,
            Condition::Own(fact) => self.is_true(fact, query.slot, query),
            _ => false,
        }
    }

    fn compares(&self, condition: Condition, query: &Query) -> bool {
        let slot = query.slot;
        let (allies, foes) = (self.allies_of(slot), self.foes_of(slot));
        let mean = |slots, gauge: Gauge| self.mean_of(slots, |fighter| gauge.of(fighter));
        match condition {
            Condition::Always => true,
            Condition::Allowed => !query.skill.is_reserved() && !self.uses_enemy_column(slot),
            Condition::CannotPay => {
                let fighter = self.fighter(slot);
                !can_afford(fighter, mp_cost(fighter, &query.skill))
            }
            Condition::Acting => query.acting,
            Condition::TiresOfTwoActions => {
                self.acted_twice[usize::from(slot)] && !query.skill.fits_two_actions()
            }
            Condition::Scripted => self.uses_enemy_column(slot),
            Condition::ModeIs(modes) => modes.contains(&self.state.mode),
            Condition::TacticIs(tactic) => query.tactic == tactic,
            Condition::OwnHeadwind => self.state.sides[side_of(slot)].headwind,
            Condition::FoesOnly(shield) => self.shields_only(1 - side_of(slot), shield),
            Condition::EvenDefense => self.has_even_match(Slots::one(slot), foes),
            Condition::EvenDefenseOfAnAlly => {
                let mut everyone = foes;
                allies.iter().for_each(|ally| everyone.push(ally));
                side_of(slot) == 1 && self.has_even_match(allies, everyone)
            }
            Condition::Frail => self.overwhelms(foes, allies),
            Condition::Fragile => self.overwhelms(allies, foes),
            Condition::Sturdy => mean(allies, Gauge::Attack) * 2 <= mean(foes, Gauge::Defense),
            Condition::Slower => mean(allies, Gauge::Agility) <= mean(foes, Gauge::Agility),
            Condition::Outpaced(gap) => {
                let pace =
                    |slots: Slots| slots.iter().map(|id| Gauge::Agility.of(self.fighter(id)));
                pace(foes).max().unwrap_or(0) - pace(allies).min().unwrap_or(0) >= gap
            }
            Condition::HitHard => {
                let seeing = self.fitting(foes, &[Fact::Free(Effect::Blindness)], query);
                mean(allies, Gauge::Defense) * 2 <= mean(seeing, Gauge::Attack)
            }
            Condition::StrikeHard => {
                mean(foes, Gauge::Attack) * 3 > mean(allies, Gauge::Defense) * 2
            }
            Condition::MeanIsOne(gauge) => mean(foes, gauge) == 1,
            _ => self.resists(condition, query),
        }
    }

    fn resists(&self, condition: Condition, query: &Query) -> bool {
        let (allies, foes) = (self.allies_of(query.slot), self.foes_of(query.slot));
        let tier = |slot: u8, element: u8| i32::from(self.fighter(slot).resistance(element));
        let breaths = |slot| {
            BREATH_ELEMENTS
                .map(|element| tier(slot, element))
                .iter()
                .sum()
        };
        let total = |slots: Slots, value: &dyn Fn(u8) -> i32| slots.iter().map(value).sum::<i32>();
        let mean = |slots: Slots, value: &dyn Fn(u8) -> i32| {
            let count = i32::try_from(slots.as_slice().len()).unwrap_or(0);
            total(slots, value).checked_div(count).unwrap_or(0)
        };
        let whole = |slot| {
            let elements = RESISTED_ELEMENTS;
            elements.map(|element| tier(slot, element)).sum::<i32>() / 30
        };
        match condition {
            Condition::MeanTier {
                element,
                above,
                among,
            } => {
                let element = element.unwrap_or(query.skill.element);
                mean(self.fitting(foes, among, query), &|slot| {
                    tier(slot, element)
                }) > above
            }
            Condition::AlliesResistBreaths => {
                let count = i32::try_from(allies.as_slice().len() * 2).unwrap_or(0);
                total(allies, &breaths).checked_div(count).unwrap_or(0) > 4
            }
            Condition::FoesResistBreaths => mean(foes, &|slot| breaths(slot) / 2) > 4,
            Condition::AlliesLackResistances => mean(allies, &whole) < 5,
            Condition::FoesResist => mean(foes, &whole) > 1,
            Condition::StagesOutOfReach => {
                mean(foes, &|slot| tier(slot, MARTYR_ELEMENT)) > 4
                    || !foes.iter().any(|slot| self.may_still_weaken(slot))
            }
            Condition::MartyrAmongVulnerable => {
                let own = self.fighter(query.slot);
                !self.others_of(query.slot).as_slice().is_empty()
                    && i32::from(own.hp) <= Share::Tenth.of(own.max_hp)
                    && total(foes, &|slot| tier(slot, MARTYR_ELEMENT)) < 3
            }
            _ => false,
        }
    }

    fn fitting(&self, slots: Slots, facts: &[Fact], query: &Query) -> Slots {
        let mut kept = Slots::default();
        for slot in slots.iter() {
            if self.satisfies(slot, facts, query) {
                kept.push(slot);
            }
        }
        kept
    }

    fn shields_only(&self, side: usize, shield: SideShield) -> bool {
        let side = &self.state.sides[side];
        let raised = (side.headwind, side.interceptor.is_some());
        !side.sealed
            && raised
                == match shield {
                    SideShield::Headwind => (true, false),
                    SideShield::Interceptor => (false, true),
                }
    }

    fn has_even_match(&self, strikers: Slots, foes: Slots) -> bool {
        let defenses = foes.iter().map(|foe| Gauge::Defense.of(self.fighter(foe)));
        let softest = defenses.min().unwrap_or(0);
        strikers.iter().any(|slot| {
            let strength = Gauge::Attack.of(self.fighter(slot));
            (softest >> 1..=softest * 2).contains(&strength)
        })
    }

    fn overwhelms(&self, strikers: Slots, victims: Slots) -> bool {
        let mean = |slots, gauge: Gauge| self.mean_of(slots, |fighter| gauge.of(fighter));
        let blows = mean(strikers, Gauge::Attack) * 3 - mean(victims, Gauge::Defense) * 3 / 2;
        mean(victims, Gauge::Hp) <= blows
    }

    fn has_breathless_caster(&self, slot: u8) -> bool {
        let mut found = true;
        for ally in self.others_of(slot).iter() {
            let fighter = self.fighter(ally);
            if fighter.is_dazed() {
                continue;
            }
            found = BREATHLESS_SKILLS.iter().any(|&id| fighter.knows(id));
            if found && fighter.mp <= SPENT_MANA {
                return true;
            }
        }
        found
    }

    fn keeps_mana_for_breath(&self, query: &Query) -> Result<bool, SimError> {
        let fighter = self.fighter(query.slot);
        let mut dearest = 0;
        for id in fighter
            .known_skills()
            .filter(|id| BREATH_SKILLS.contains(id))
        {
            dearest = dearest.max(mp_cost(fighter, &self.rules.skill(id)?));
        }
        let left = i32::from(fighter.mp) - mp_cost(fighter, &query.skill);
        Ok(dearest > 0 && left >= dearest)
    }

    fn heals_too_little(&mut self, query: &Query) -> Result<bool, SimError> {
        for ally in self.allies_of(query.slot).iter() {
            let missing = self.fighter(ally).missing_hp();
            let healed = match query.skill.rule {
                Some(Rule::Healing(healing)) if self.heals_fully(&query.skill, healing, ally) => {
                    missing
                }
                Some(Rule::Healing(_)) => {
                    self.estimate(query.slot, ally, &query.skill, Edge::High)?
                }
                Some(
                    Rule::Revival(Revival::WholeSide) | Rule::Special(Special::ReleaseHealing),
                ) => missing,
                _ => 0,
            };
            if healed < missing {
                return Ok(true);
            }
        }
        Ok(false)
    }
}
