use core::cmp::Ordering;

use super::first_or;
use super::plan::{
    Camp, Foresight, Key, Lure, Need, Order, Otherwise, Pass, Prize, Search, Term, bit,
};
use crate::effects::Effect;
use crate::engine::{Engine, Slots};
use crate::error::SimError;
use crate::estimate::Edge;
use crate::fighter::Fighter;
use crate::gauge::Gauge;
use crate::rules::SKILL_ATTACK;
use crate::skill::Skill;
use crate::spec::Traits;
use crate::state::{StatKind, side_of};

const MAX_KEYS: usize = 4;
const RESISTANT_TIER: u8 = 5;
const LOWEST_STAGE: i8 = -2;
const HIGHEST_STAGE: i8 = 2;
const BREATH_ELEMENTS: [u8; 2] = [11, 12];
const DRAIN_MARGIN: i32 = 5;

#[derive(Debug, Clone, Copy, Default)]
struct Outlook {
    most: i32,
    least: i32,
}

struct Held {
    slot: Option<u8>,
    rank: [bool; 2],
    values: [i32; MAX_KEYS],
}

#[derive(Clone, Copy)]
struct Candidate<'a> {
    actor: u8,
    slot: u8,
    skill: &'a Skill,
    outlook: Outlook,
}

impl Key {
    fn compare(self, value: i32, held: i32) -> Option<Ordering> {
        match self.order {
            Order::Most => Some(value.cmp(&held)),
            Order::Least => Some(held.cmp(&value)),
            Order::LeastFromZero => Some(held.max(0).cmp(&value)),
            Order::Same => (value == held).then_some(Ordering::Equal),
        }
    }
}

fn attributes(fighter: &Fighter) -> i32 {
    [Gauge::Attack, Gauge::Defense, Gauge::Agility, Gauge::Wisdom]
        .map(|gauge| gauge.of(fighter))
        .iter()
        .sum()
}

fn staged_attack(fighter: &Fighter) -> i32 {
    let attack = Gauge::Attack.of(fighter);
    let stage = i32::from(fighter.stages.get(StatKind::Attack).level);
    attack + ((attack >> 2) * (stage + 3)) / 2
}

pub(super) fn is_soft(fighter: &Fighter) -> bool {
    !fighter.traits.has(Traits::METAL_BODY) || fighter.has(Effect::WeakenedResistance)
}

fn is_free_of(fighter: &Fighter, effects: u32) -> bool {
    Effect::ALL
        .iter()
        .all(|&effect| effects & bit(effect) == 0 || !fighter.has(effect))
}

impl Engine<'_, '_> {
    pub(super) fn camp(&self, slot: u8, camp: Camp) -> Slots {
        let side = side_of(slot);
        match camp {
            Camp::Allies => self.standing_members(side),
            Camp::Foes => self.standing_members(1 - side),
            Camp::Fallen => self.filtered(self.side_members(side), |_, one| one.is_down()),
        }
    }

    pub(super) fn search(
        &mut self,
        actor: u8,
        skill: &Skill,
        search: &Search,
    ) -> Result<Option<u8>, SimError> {
        let members = self.camp(actor, search.camp);
        for pass in search.passes.iter().chain(search.rest) {
            if let Some(slot) = self.try_pass(actor, skill, members, pass)? {
                return Ok(Some(slot));
            }
        }
        Ok(match search.otherwise {
            Otherwise::Nobody => None,
            Otherwise::Itself => Some(actor),
            Otherwise::Anyone { counted } => {
                Some(self.someone(members, if counted { members } else { Slots::default() }))
            }
        })
    }

    pub(super) fn someone(&mut self, members: Slots, counted: Slots) -> u8 {
        let count = u32::try_from(counted.as_slice().len()).unwrap_or(0);
        let steps = usize::try_from(self.roll(count)).unwrap_or(0);
        let rank = steps.saturating_sub(1);
        members
            .iter()
            .nth(rank)
            .unwrap_or_else(|| first_or(members, 0))
    }

    fn try_pass(
        &mut self,
        actor: u8,
        skill: &Skill,
        members: Slots,
        pass: &Pass,
    ) -> Result<Option<u8>, SimError> {
        let mut held = Held {
            slot: None,
            rank: [false; 2],
            values: core::array::from_fn(|index| pass.keys.get(index).map_or(0, |key| key.start)),
        };
        for slot in members.iter() {
            let outlook = match pass.foresight {
                Foresight::Blind | Foresight::AfterCheck => Outlook::default(),
                Foresight::BeforeCheck => self.foresee(actor, slot, skill, false)?,
                Foresight::BothBounds => self.foresee(actor, slot, skill, true)?,
            };
            let mut candidate = Candidate {
                actor,
                slot,
                skill,
                outlook,
            };
            if !self.fits(pass, &candidate)? {
                continue;
            }
            if pass.foresight == Foresight::AfterCheck {
                candidate.outlook = self.foresee(actor, slot, skill, false)?;
            }
            self.weigh_candidate(pass, &candidate, &mut held)?;
        }
        Ok(held.slot)
    }

    fn foresee(
        &mut self,
        actor: u8,
        slot: u8,
        skill: &Skill,
        both: bool,
    ) -> Result<Outlook, SimError> {
        let most = self.estimate(actor, slot, skill, Edge::High)?;
        let least = if both {
            self.estimate(actor, slot, skill, Edge::Low)?
        } else {
            0
        };
        Ok(Outlook { most, least })
    }

    fn weigh_candidate(
        &mut self,
        pass: &Pass,
        candidate: &Candidate<'_>,
        held: &mut Held,
    ) -> Result<(), SimError> {
        let rank = self.prize_rank(pass.prize, candidate);
        if rank < held.rank {
            return Ok(());
        }
        let skipped = match pass.prize {
            Prize::Kill { skipped } if held.rank[0] => skipped,
            _ => 0,
        };
        let mut values = [0; MAX_KEYS];
        for (value, key) in values.iter_mut().zip(pass.keys) {
            *value = self.value(key.term, candidate)?;
        }
        let mut better =
            held.slot.is_none() || rank > held.rank || self.lures(pass, candidate.slot, held);
        let mut verdict = Some(Ordering::Equal);
        for (index, key) in pass.keys.iter().enumerate().skip(skipped) {
            verdict = key.compare(values[index], held.values[index]);
            if verdict != Some(Ordering::Equal) {
                break;
            }
        }
        better |= match verdict {
            Some(Ordering::Greater) => true,
            Some(Ordering::Equal) if pass.tosses => self.draw() & 1 == 1,
            _ => false,
        };
        if better {
            *held = Held {
                slot: Some(candidate.slot),
                rank,
                values,
            };
        }
        Ok(())
    }

    fn prize_rank(&self, prize: Prize, candidate: &Candidate<'_>) -> [bool; 2] {
        let fighter = self.fighter(candidate.slot);
        let kills = i32::from(fighter.hp) <= candidate.outlook.most;
        let hunted = Some(fighter.family) == candidate.skill.hunted_family();
        match prize {
            Prize::Nothing => [false; 2],
            Prize::Kill { .. } => [kills, false],
            Prize::Metal => [fighter.traits.has(Traits::METAL_BODY), false],
            Prize::Family => [hunted, false],
            Prize::KillThenFamily => [kills, hunted],
            Prize::DeepBreath => [fighter.has(Effect::DeepBreath), false],
        }
    }

    fn lures(&self, pass: &Pass, slot: u8, held: &Held) -> bool {
        let intercepts = self.state.sides[side_of(slot)].interceptor == Some(slot);
        match pass.lure {
            Lure::Nothing => false,
            Lure::Interceptor => !held.rank[0] && intercepts,
            Lure::Breather => intercepts || self.has(slot, Effect::DeepBreath),
        }
    }

    fn fits(&self, pass: &Pass, candidate: &Candidate<'_>) -> Result<bool, SimError> {
        let fighter = self.fighter(candidate.slot);
        if !is_free_of(fighter, pass.free_of)
            || pass.under.is_some_and(|effect| !fighter.has(effect))
        {
            return Ok(false);
        }
        for need in pass.needs {
            if !self.meets_need(*need, candidate)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    fn meets_need(&self, need: Need, candidate: &Candidate<'_>) -> Result<bool, SimError> {
        let fighter = self.fighter(candidate.slot);
        let tier = fighter.resistance(candidate.skill.element);
        let stage = |stat| fighter.stages.get(stat).level;
        Ok(match need {
            Need::Affected => tier < RESISTANT_TIER,
            Need::Unaffected => tier >= RESISTANT_TIER,
            Need::Soft => is_soft(fighter),
            Need::Mana => fighter.mp != 0,
            Need::Raisable(stat) => stage(stat) < HIGHEST_STAGE,
            Need::Lowerable(stat) => stage(stat) > LOWEST_STAGE,
            Need::Lowered => StatKind::ALL
                .iter()
                .any(|&stat| stage(stat) != LOWEST_STAGE),
            Need::Above(gauge, floor) => gauge.of(fighter) > floor,
            Need::Below(gauge, limit) => gauge.of(fighter) < limit,
            Need::WiseSkill => self.knows_any(fighter, Skill::is_wise)?,
            Need::NoWiseSkill => !self.knows_any(fighter, Skill::is_wise)?,
            Need::SkillWith(flag) => self.knows_any(fighter, |skill| skill.has(flag))?,
            Need::BarrierRoom => fighter.effects.level(Effect::BreathBarrier) < 2,
            Need::NoMildPoison => fighter.effects.level(Effect::Poison) != 1,
            Need::NoVenom => fighter.effects.level(Effect::Poison) != 2,
            Need::Survives => i32::from(fighter.hp) > candidate.outlook.most,
            Need::Harmed => candidate.outlook.least >= 0,
        })
    }

    pub(super) fn knows_any(
        &self,
        fighter: &Fighter,
        wanted: impl Fn(&Skill) -> bool,
    ) -> Result<bool, SimError> {
        for skill_id in fighter.known_skills() {
            if wanted(&self.rules.skill(skill_id)?) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn value(&mut self, term: Term, candidate: &Candidate<'_>) -> Result<i32, SimError> {
        let attacked = if term == Term::TwiceDefenseAndAttacked {
            let attack = self.rules.skill(SKILL_ATTACK)?;
            self.estimate(candidate.actor, candidate.slot, &attack, Edge::High)?
        } else {
            0
        };
        let level = i32::from(self.fighter(candidate.actor).level);
        let fighter = self.fighter(candidate.slot);
        let raw = i32::from(fighter.hp) - candidate.outlook.most;
        let twice_defense = Gauge::Defense.of(fighter) * 2;
        let breaths = BREATH_ELEMENTS.map(|element| i32::from(fighter.resistance(element)));
        let (mildest, worst) = (breaths[0].min(breaths[1]), breaths[0].max(breaths[1]));
        Ok(match term {
            Term::Of(gauge) => gauge.of(fighter),
            Term::Twice(first, second) => first.of(fighter) * 2 + second.of(fighter),
            Term::Tier => i32::from(fighter.resistance(candidate.skill.element)),
            Term::Tension => i32::from(fighter.tension),
            Term::Remnant => raw.max(0),
            Term::RawRemnant => raw,
            Term::TwiceDefenseAndRemnant => twice_defense + raw.max(0),
            Term::TwiceDefenseAndAttacked => {
                twice_defense + (i32::from(fighter.hp) - attacked).max(0)
            }
            Term::StagedAttack => staged_attack(fighter),
            Term::TwiceStagedAttackAndAgility => {
                staged_attack(fighter) * 2 + Gauge::Agility.of(fighter)
            }
            Term::Attributes => attributes(fighter),
            Term::AttributesAndTwiceHp => attributes(fighter) + i32::from(fighter.hp) * 2,
            Term::BreathTiers => mildest * 2 + worst,
            Term::WorstBreathTier => worst,
            Term::ManaAfterDrain => i32::from(fighter.mp) - level - DRAIN_MARGIN,
            Term::AttackIfMetal if fighter.traits.has(Traits::METAL_BODY) => {
                Gauge::Attack.of(fighter)
            }
            Term::AttackIfMetal => 0,
        })
    }
}
