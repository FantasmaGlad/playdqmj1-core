use super::condition::Query;
use crate::effects::Effect;
use crate::engine::Engine;
use crate::fighter::{Fighter, Marks};
use crate::gauge::Gauge;
use crate::skill::GROUP_WEAPONS;
use crate::spec::MAX_KNOWN_SKILLS;
use crate::state::{StatKind, side_of};

const RESISTANT_TIER: u8 = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Share {
    Tenth,
    Quarter,
    Half,
    ThreeQuarters,
    AllButAQuarter,
}

impl Share {
    pub fn of(self, whole: u16) -> i32 {
        let whole = i32::from(whole);
        match self {
            Self::Tenth => whole / 10,
            Self::Quarter => whole >> 2,
            Self::Half => whole >> 1,
            Self::ThreeQuarters => (whole * 3) >> 2,
            Self::AllButAQuarter => whole - (whole >> 2),
        }
    }
}

pub(super) type Skills = &'static [(u8, u8)];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Fact {
    Under(Effect),
    RevivalGranted,
    Hurt,
    Waits,
    Unspent,
    Plans(&'static [u8]),
    TierBelow { element: u8, tier: u8 },
    Free(Effect),
    Venomous,
    PoisonLooms,
    AnyOf(&'static [Self]),
    Fallen,
    StageOver(StatKind, i8),
    StageUnder(StatKind, i8),
    Staged,
    TenseFrom(u8),
    TenseAt(u8),
    AtLeast(Gauge, i32),
    AtMost(Gauge, i32),
    Equals(Gauge, i32),
    Unlike(Gauge, i32),
    AtMostOwn(Gauge, Gauge, i32),
    UnderOwn(Gauge, Gauge, i32),
    HpAndDefenseFrom(i32),
    ManaFellsOwn,
    Unhurt,
    HpWithin(Share),
    HpOver(Share),
    ManaWithin(Share),
    LacksMana,
    Endowed(u32),
    AdeptOfSkill(u8),
    Family(u8),
    GroupWeapon,
    Knows(Skills),
    Ignores(Skills),
    TierUnder(u8),
    Unaffected,
    Unsealed,
    SideTouched,
}

fn knows_one_of(fighter: &Fighter, skills: Skills) -> bool {
    let holds = |id| match id {
        0 => fighter.known_skills().count() < MAX_KNOWN_SKILLS,
        _ => fighter.knows(id),
    };
    skills
        .iter()
        .any(|&(first, last)| (first..=last).any(holds))
}

fn poison_looms(fighter: &Fighter) -> bool {
    let dose = match fighter.effects.level(Effect::Poison) {
        0 => return false,
        1 => fighter.max_hp >> 4,
        _ => fighter.max_hp / 6,
    };
    fighter.hp <= dose.max(1) * 2
}

impl Engine<'_, '_> {
    pub(super) fn satisfies(&self, slot: u8, facts: &[Fact], query: &Query) -> bool {
        facts.iter().all(|&fact| self.is_true(fact, slot, query))
    }

    pub(super) fn is_true(&self, fact: Fact, slot: u8, query: &Query) -> bool {
        let fighter = self.fighter(slot);
        let stage = |stat| fighter.stages.get(stat).level;
        match fact {
            Fact::Under(effect) => fighter.has(effect),
            Fact::Waits => query.acting && !fighter.marks.has(Marks::TURN_DONE),
            Fact::Unspent => !query.acting || !fighter.marks.has(Marks::TURN_DONE),
            Fact::Plans(skills) => skills.contains(&self.chosen[usize::from(slot)]),
            Fact::TierBelow { element, tier } => fighter.resistance(element) < tier,
            Fact::Hurt => fighter.marks.has(Marks::HURT),
            Fact::RevivalGranted => fighter.marks.has(Marks::REVIVAL_GRANTED),
            Fact::Free(effect) => !fighter.has(effect),
            Fact::Venomous => fighter.effects.level(Effect::Poison) == 2,
            Fact::PoisonLooms => poison_looms(fighter),
            Fact::AnyOf(facts) => facts.iter().any(|&one| self.is_true(one, slot, query)),
            Fact::Fallen => fighter.is_down(),
            Fact::StageOver(stat, level) => stage(stat) > level,
            Fact::StageUnder(stat, level) => stage(stat) < level,
            Fact::Staged => StatKind::ALL.iter().any(|&stat| stage(stat) != 0),
            Fact::TenseFrom(least) => fighter.tension >= least,
            Fact::TenseAt(level) => fighter.tension == level,
            Fact::Endowed(traits) => fighter.traits.has(traits),
            Fact::AdeptOfSkill(element) => {
                query.skill.element == element && fighter.traits.is_element_adept(element)
            }
            Fact::Family(family) => fighter.family == family,
            Fact::GroupWeapon => GROUP_WEAPONS.contains(&fighter.weapon),
            Fact::Knows(skills) => knows_one_of(fighter, skills),
            Fact::Ignores(skills) => !knows_one_of(fighter, skills),
            Fact::TierUnder(tier) => fighter.resistance(query.skill.element) < tier,
            Fact::Unaffected => fighter.resistance(query.skill.element) >= RESISTANT_TIER,
            Fact::Unsealed => !self.state.sides[side_of(slot)].sealed,
            Fact::SideTouched => {
                let side = &self.state.sides[side_of(slot)];
                side.sealed || side.headwind || side.interceptor.is_some()
            }
            _ => self.measures(fact, slot, query),
        }
    }

    fn measures(&self, fact: Fact, slot: u8, query: &Query) -> bool {
        let (fighter, own) = (self.fighter(slot), self.fighter(query.slot));
        let (hp, mp) = (Gauge::Hp.of(fighter), Gauge::Mp.of(fighter));
        match fact {
            Fact::AtLeast(gauge, floor) => gauge.of(fighter) >= floor,
            Fact::AtMost(gauge, ceiling) => gauge.of(fighter) <= ceiling,
            Fact::Equals(gauge, value) => gauge.of(fighter) == value,
            Fact::Unlike(gauge, value) => gauge.of(fighter) != value,
            Fact::AtMostOwn(gauge, other, percent) => {
                gauge.of(fighter) <= other.of(own) * percent / 100
            }
            Fact::UnderOwn(gauge, other, percent) => {
                gauge.of(fighter) < other.of(own) * percent / 100
            }
            Fact::HpAndDefenseFrom(floor) => hp + Gauge::Defense.of(fighter) >= floor,
            Fact::ManaFellsOwn => Gauge::Hp.of(own) <= (mp + i32::from(fighter.level)) * 2,
            Fact::Unhurt => fighter.hp >= fighter.max_hp,
            Fact::HpWithin(share) => hp <= share.of(fighter.max_hp),
            Fact::HpOver(share) => hp > share.of(fighter.max_hp),
            Fact::ManaWithin(share) => mp <= share.of(fighter.max_mp),
            Fact::LacksMana => fighter.missing_mp() > 0,
            _ => false,
        }
    }
}
