use super::super::condition::Condition::{All, MeanTier};
use super::super::condition::{Camp, Condition};
use super::super::fact::Fact::{AnyOf, Endowed, Free, Knows, StageUnder, TenseFrom, Under};
use super::super::fact::{Fact, Skills};
use crate::effects::Effect;
use crate::spec::Traits;
use crate::state::StatKind::{Agility, Attack, Defense, Wisdom};

pub type Rule = (u16, Condition);
pub type Facts = &'static [Fact];

pub const FOES: Camp = Camp::Foes;
pub const ALLIES: Camp = Camp::Allies;
pub const OTHERS: Camp = Camp::Others;
pub const MEMBERS: Camp = Camp::Members;
pub const HIGHEST: i32 = 999;

pub const HEAVY: Skills = &[
    (3, 4),
    (7, 8),
    (11, 12),
    (15, 16),
    (19, 20),
    (23, 24),
    (29, 30),
    (81, 81),
];
pub const HEALING: Skills = &[(32, 36), (164, 164)];
pub const REVIVING: Skills = &[(39, 40)];
pub const CURING: Skills = &[(43, 43)];
pub const NURSING: Skills = &[(32, 38), (188, 188)];
pub const BREATHS: Skills = &[(72, 79)];
pub const EXHALED: Skills = &[(72, 79), (153, 157), (173, 173)];
pub const DANCES: Skills = &[(158, 164)];
pub const SPELLS: Skills = &[(1, 24), (29, 70), (81, 82), (187, 188)];
pub const LAST_SPELLS: Skills = &[(81, 82), (187, 188)];
pub const POWERS: Skills = &[(1, 24), (32, 33), (35, 35), (164, 164), (181, 181)];
pub const OWN_POWERS: Skills = &[(1, 24), (32, 33), (164, 164), (181, 181)];
pub const BLOWS: Skills = &[
    (0, 24),
    (72, 79),
    (81, 81),
    (84, 106),
    (109, 146),
    (153, 157),
    (193, 193),
    (229, 229),
    (233, 234),
];
pub const EVERYTHING: Skills = &[(1, 197)];

pub const WEAK_NERVES: Fact = Fact::TierBelow {
    element: 21,
    tier: 4,
};
pub const RELIEF: Skills = &[(32, 36), (39, 40), (164, 164), (182, 183), (188, 188)];
pub const PLAIN_METAL: Facts = &[
    Endowed(Traits::METAL_BODY),
    Free(Effect::WeakenedResistance),
];
pub const DAZED: Fact = AnyOf(&[Under(Effect::Sleep), Under(Effect::Paralysis)]);
pub const CASTER: Facts = &[
    Fact::Unsealed,
    Free(Effect::SpellSeal),
    Free(Effect::Paralysis),
    Free(Effect::Sleep),
    Free(Effect::Confusion),
    Free(Effect::Pinned),
    Free(Effect::Stun),
    Knows(CURING),
];
pub const ILL: Facts = &[AnyOf(&[
    Under(Effect::Sleep),
    Under(Effect::Paralysis),
    Under(Effect::Confusion),
    Under(Effect::Poison),
    Under(Effect::Blindness),
    Under(Effect::SpellSeal),
    Under(Effect::DanceSeal),
    Under(Effect::BreathSeal),
    Under(Effect::WeakenedResistance),
    Under(Effect::Pinned),
    Under(Effect::CriticalWard),
    StageUnder(Attack, 0),
    StageUnder(Defense, 0),
    StageUnder(Agility, 0),
    StageUnder(Wisdom, 0),
])];
pub const TOUCHED: Facts = &[AnyOf(&[
    Fact::SideTouched,
    Fact::Staged,
    TenseFrom(1),
    Under(Effect::Shroud),
    Under(Effect::Confusion),
    Under(Effect::Pinned),
    Under(Effect::Stun),
    Under(Effect::SpellSeal),
    Under(Effect::DanceSeal),
    Under(Effect::BreathSeal),
    Under(Effect::PreparedHealing),
    Under(Effect::PreparedRevival),
    Fact::RevivalGranted,
    Under(Effect::Blindness),
    Under(Effect::SpellMirror),
    Under(Effect::DeepBreath),
    Under(Effect::Exposed),
    Under(Effect::ActionWard),
    Under(Effect::FortifiedResistance),
    Under(Effect::WeakenedResistance),
    Under(Effect::CriticalWard),
    Under(Effect::BreathBarrier),
    Under(Effect::Regeneration),
    Under(Effect::Dodge),
    Under(Effect::Memorizing),
])];

pub const fn all(camp: Camp, facts: Facts) -> Condition {
    All(camp, facts)
}

pub const fn resistant(element: u8, among: Facts) -> Condition {
    MeanTier {
        element: Option::Some(element),
        above: 4,
        among,
    }
}

pub const fn resistant_to_skill(above: i32) -> Condition {
    MeanTier {
        element: None,
        above,
        among: &[],
    }
}
