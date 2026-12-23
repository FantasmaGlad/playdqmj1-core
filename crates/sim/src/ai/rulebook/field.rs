use super::super::condition::Condition;
use super::super::condition::Condition::{
    Always, Both, Exactly, Fells, MoreThan, Never, NoOne, Slip, Some,
};
use super::super::fact::Fact;
use super::super::fact::Fact::{
    AtLeast, AtMostOwn, Endowed, Free, Ignores, Knows, StageOver, TenseFrom, TierUnder, Under,
};
use super::terms::{
    ALLIES, BLOWS, BREATHS, DANCES, EVERYTHING, EXHALED, FOES, HEAVY, LAST_SPELLS, OTHERS,
    PLAIN_METAL, POWERS, RELIEF, Rule, SPELLS, TOUCHED, WEAK_NERVES, all, resistant,
};
use crate::effects::Effect;
use crate::gauge::Gauge;
use crate::spec::Traits;
use crate::state::BattleMode;
use crate::state::StatKind::{Agility, Attack, Defense, Wisdom};

pub const SKILLED_FOE_RULES: &[Rule] = &[
    (184, Some(FOES, &[Knows(HEAVY)])),
    (185, NoOne(FOES, &[Knows(BLOWS)])),
    (186, NoOne(FOES, &[Knows(POWERS)])),
    (188, NoOne(FOES, &[Knows(EVERYTHING)])),
    (189, NoOne(FOES, TOUCHED)),
    (190, NoOne(FOES, &[Knows(SPELLS)])),
    (191, NoOne(FOES, &[Free(Effect::SpellSeal), Knows(SPELLS)])),
    (
        192,
        resistant(17, &[Free(Effect::SpellSeal), Ignores(LAST_SPELLS)]),
    ),
    (193, NoOne(FOES, &[Knows(EXHALED)])),
    (
        194,
        NoOne(FOES, &[Free(Effect::BreathSeal), Knows(EXHALED)]),
    ),
    (
        195,
        resistant(17, &[Free(Effect::BreathSeal), Ignores(&[(173, 173)])]),
    ),
    (196, NoOne(FOES, &[Knows(BREATHS)])),
    (
        197,
        NoOne(FOES, &[Free(Effect::BreathSeal), Knows(BREATHS)]),
    ),
    (199, NoOne(FOES, &[Knows(DANCES)])),
    (200, NoOne(FOES, &[Free(Effect::DanceSeal), Knows(DANCES)])),
    (201, resistant(19, &[Free(Effect::DanceSeal)])),
    (202, resistant(20, &[Free(Effect::Confusion)])),
    (203, resistant(20, &[Free(Effect::Paralysis)])),
    (204, resistant(23, &[Free(Effect::Sleep)])),
    (205, resistant(15, &[Free(Effect::Poison)])),
    (206, resistant(14, &[Free(Effect::Blindness)])),
    (207, resistant(16, &[AtLeast(Gauge::Mp, 1)])),
    (208, resistant(24, &[StageOver(Attack, -1)])),
    (
        209,
        resistant(
            25,
            &[StageOver(Defense, -1), Fact::Unlike(Gauge::Defense, 1)],
        ),
    ),
    (
        210,
        resistant(
            26,
            &[StageOver(Agility, -1), Fact::Unlike(Gauge::Agility, 1)],
        ),
    ),
    (
        211,
        resistant(27, &[StageOver(Wisdom, -1), Fact::Unlike(Gauge::Wisdom, 1)]),
    ),
    (212, resistant(21, &[Free(Effect::Stun)])),
    (213, Condition::StagesOutOfReach),
];

pub const LATE_RULES: &[Rule] = &[
    (214, Some(FOES, &[Fact::HpAndDefenseFrom(1_400)])),
    (215, Never),
    (216, Condition::SwiftKill),
    (
        217,
        Both(
            &Exactly(1, FOES, &[]),
            &Some(FOES, &[TierUnder(4), AtMostOwn(Gauge::Hp, Gauge::Hp, 60)]),
        ),
    ),
    (220, Condition::ModeIs(&[BattleMode::WifiSynced])),
    (221, Condition::ModeIs(&[BattleMode::Arena])),
    (
        222,
        Condition::ModeIs(&[BattleMode::WifiA, BattleMode::WifiB]),
    ),
    (225, Never),
    (226, Condition::TacticIs(3)),
    (241, Fells(0)),
    (242, Fells(1)),
    (245, all(FOES, &[TenseFrom(1)])),
    (246, Some(FOES, &[Fact::TenseAt(1)])),
    (247, Some(FOES, &[TenseFrom(2)])),
    (248, Condition::StrikeHard),
    (249, Some(FOES, &[Endowed(Traits::EVASIVE)])),
    (250, Condition::Outpaced(50)),
    (251, Condition::Outpaced(100)),
    (266, Always),
    (268, Always),
    (270, Condition::FoesResist),
    (272, Condition::FoesResistBreaths),
    (
        276,
        Both(&Condition::Scripted, &NoOne(ALLIES, &[Fact::Hurt])),
    ),
    (
        114,
        Both(
            &Some(ALLIES, &[Fact::Waits, Fact::Plans(&[105])]),
            &Some(FOES, &[WEAK_NERVES]),
        ),
    ),
    (
        158,
        Some(
            FOES,
            &[Fact::Waits, Fact::Plans(&[65, 120, 121]), WEAK_NERVES],
        ),
    ),
    (
        265,
        Some(
            OTHERS,
            &[Fact::Unspent, Knows(RELIEF), AtLeast(Gauge::Mp, 40)],
        ),
    ),
    (277, Condition::TiresOfTwoActions),
    (279, Never),
    (282, Slip(&MoreThan(1, FOES, PLAIN_METAL))),
    (283, Slip(&all(FOES, PLAIN_METAL))),
    (285, NoOne(FOES, &[StageOver(Attack, -2)])),
    (
        286,
        NoOne(FOES, &[StageOver(Defense, -2), AtLeast(Gauge::Defense, 2)]),
    ),
    (
        287,
        NoOne(FOES, &[StageOver(Agility, -2), AtLeast(Gauge::Agility, 1)]),
    ),
    (
        288,
        NoOne(FOES, &[StageOver(Wisdom, -2), AtLeast(Gauge::Wisdom, 1)]),
    ),
    (289, Never),
    (290, Never),
    (291, Never),
    (292, Some(FOES, &[Endowed(Traits::ACTS_FIRST)])),
    (294, Some(FOES, &[Under(Effect::Dodge)])),
    (295, all(FOES, &[Under(Effect::Dodge)])),
    (304, Condition::Bargain),
];
