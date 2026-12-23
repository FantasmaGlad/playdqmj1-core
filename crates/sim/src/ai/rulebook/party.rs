use super::super::condition::Condition::{
    Always, Both, Doomed, Exactly, MoreThan, Never, NoOne, Own, Slip, Some, Threatened,
};
use super::super::condition::{Condition, SideShield};
use super::super::fact::Fact::{
    AnyOf, AtMost, AtMostOwn, Endowed, Equals, Fallen, Free, HpOver, HpWithin, Ignores, Knows,
    ManaWithin, StageOver, StageUnder, TenseFrom, TierUnder, Under, UnderOwn,
};
use super::super::fact::{Fact, Share};
use super::terms::{
    ALLIES, BREATHS, CASTER, DANCES, DAZED, FOES, Facts, HEALING, HEAVY, HIGHEST, ILL, MEMBERS,
    NURSING, OTHERS, OWN_POWERS, REVIVING, Rule, all,
};
use crate::effects::Effect;
use crate::estimate::Edge;
use crate::gauge::Gauge;
use crate::spec::Traits;
use crate::state::StatKind::{Agility, Attack, Defense, Wisdom};

const fn spent(ready: Facts) -> Condition {
    Some(OTHERS, ready)
}

macro_rules! spent_caster {
    ($skills:expr $(, $seal:expr)?) => {
        spent(&[
            Free(Effect::Sleep),
            Free(Effect::Confusion),
            Free(Effect::Paralysis),
            $(Free($seal),)?
            Knows($skills),
            AtMost(Gauge::Mp, 20),
        ])
    };
}

pub const OWN_RULES: &[Rule] = &[
    (0, Always),
    (4, Never),
    (5, Never),
    (6, Condition::Acting),
    (8, Condition::Allowed),
    (9, Slip(&Condition::CannotPay)),
    (11, Slip(&Own(Under(Effect::SpellSeal)))),
    (12, Slip(&Own(Under(Effect::DanceSeal)))),
    (13, Slip(&Own(Under(Effect::BreathSeal)))),
    (14, Own(Under(Effect::Blindness))),
    (15, Own(Under(Effect::DeepBreath))),
    (16, Condition::OwnHeadwind),
    (17, Own(Under(Effect::SpellMirror))),
    (18, Own(Under(Effect::ActionWard))),
    (19, Own(Under(Effect::Dodge))),
    (20, Own(StageOver(Attack, 0))),
    (21, Own(TenseFrom(1))),
    (22, Own(TenseFrom(4))),
    (25, Own(Fact::GroupWeapon)),
    (26, Both(&MoreThan(1, FOES, &[]), &Own(Fact::GroupWeapon))),
    (28, Condition::OutperformsAttack),
    (29, Condition::EvenDefense),
    (
        30,
        NoOne(FOES, &[UnderOwn(Gauge::Defense, Gauge::Attack, 200)]),
    ),
    (
        31,
        NoOne(ALLIES, &[UnderOwn(Gauge::Agility, Gauge::Agility, 100)]),
    ),
    (
        32,
        all(FOES, &[AtMostOwn(Gauge::Agility, Gauge::Agility, 40)]),
    ),
    (33, Own(Fact::Unhurt)),
    (34, Own(Equals(Gauge::Hp, 1))),
    (36, Own(HpOver(Share::ThreeQuarters))),
    (37, Own(HpWithin(Share::ThreeQuarters))),
    (38, Own(HpWithin(Share::Half))),
    (39, Own(HpWithin(Share::Quarter))),
    (40, Own(HpWithin(Share::Tenth))),
    (49, Own(ManaWithin(Share::Half))),
    (59, Own(Ignores(BREATHS))),
    (243, Own(AtMost(Gauge::Mp, 5))),
    (256, Own(Endowed(Traits::POISON_ATTACK))),
    (257, Own(Endowed(Traits::PARALYSIS_ATTACK))),
    (258, Own(Endowed(Traits::HEALING_ADEPT))),
    (259, Own(Fact::AdeptOfSkill(1))),
    (260, Own(Fact::AdeptOfSkill(2))),
    (261, Own(Fact::AdeptOfSkill(3))),
    (262, Own(Fact::AdeptOfSkill(4))),
    (263, Own(Fact::AdeptOfSkill(5))),
    (264, Own(Fact::AdeptOfSkill(6))),
    (284, Condition::KeepsManaForBreath),
];

pub const OTHER_RULES: &[Rule] = &[
    (23, Condition::Every(OTHERS, &[Under(Effect::Paralysis)])),
    (24, Condition::Every(OTHERS, &[Under(Effect::Shroud)])),
    (43, Some(OTHERS, &[HpWithin(Share::Quarter)])),
    (46, NoOne(OTHERS, &[Fact::LacksMana])),
    (53, Some(OTHERS, &[ManaWithin(Share::Half)])),
    (56, NoOne(OTHERS, &[])),
    (57, Both(&NoOne(OTHERS, &[]), &MoreThan(1, FOES, &[]))),
    (58, Exactly(1, OTHERS, &[])),
    (60, Condition::MartyrAmongVulnerable),
    (
        61,
        Both(
            &Some(FOES, &[Under(Effect::SpellMirror)]),
            &Own(TierUnder(2)),
        ),
    ),
    (
        62,
        Both(
            &Condition::FoesOnly(SideShield::Headwind),
            &Own(TierUnder(3)),
        ),
    ),
    (
        63,
        Both(
            &Some(FOES, &[Under(Effect::PhysicalCounter)]),
            &Own(TierUnder(3)),
        ),
    ),
    (65, spent_caster!(NURSING)),
    (66, spent_caster!(HEAVY)),
    (67, Condition::BreathlessCaster),
    (68, spent_caster!(REVIVING)),
    (69, spent_caster!(BREATHS)),
    (70, spent_caster!(DANCES)),
    (71, spent_caster!(NURSING, Effect::SpellSeal)),
    (72, spent_caster!(HEAVY, Effect::SpellSeal)),
    (74, spent_caster!(REVIVING, Effect::SpellSeal)),
    (75, spent_caster!(BREATHS, Effect::BreathSeal)),
    (76, spent_caster!(DANCES, Effect::BreathSeal)),
];

pub const ALLY_RULES: &[Rule] = &[
    (
        79,
        NoOne(ALLIES, &[Free(Effect::SpellMirror), Free(Effect::Shroud)]),
    ),
    (80, all(ALLIES, &[Under(Effect::BreathBarrier)])),
    (82, all(ALLIES, &[Under(Effect::FortifiedResistance)])),
    (83, all(ALLIES, &[Under(Effect::WeakenedResistance)])),
    (85, NoOne(ALLIES, &[StageUnder(Attack, 1)])),
    (
        86,
        NoOne(
            ALLIES,
            &[StageUnder(Defense, 2), AtMost(Gauge::Defense, HIGHEST - 1)],
        ),
    ),
    (
        87,
        NoOne(
            ALLIES,
            &[StageUnder(Agility, 2), AtMost(Gauge::Agility, HIGHEST - 1)],
        ),
    ),
    (
        88,
        NoOne(
            ALLIES,
            &[StageUnder(Wisdom, 2), AtMost(Gauge::Wisdom, HIGHEST - 1)],
        ),
    ),
    (89, Some(ALLIES, &[StageUnder(Attack, 0)])),
    (
        90,
        Some(ALLIES, &[StageUnder(Defense, 0), AtMost(Gauge::Defense, 1)]),
    ),
    (
        91,
        Some(ALLIES, &[StageUnder(Agility, 0), AtMost(Gauge::Agility, 1)]),
    ),
    (
        92,
        Some(ALLIES, &[StageUnder(Wisdom, 0), AtMost(Gauge::Wisdom, 1)]),
    ),
    (94, NoOne(ALLIES, &[Under(Effect::Poison)])),
    (95, NoOne(ALLIES, &[Under(Effect::Paralysis)])),
    (97, NoOne(ALLIES, ILL)),
    (98, NoOne(MEMBERS, &[Fallen])),
    (
        99,
        NoOne(MEMBERS, &[AnyOf(&[Fallen, HpOver(Share::Quarter)])]),
    ),
    (101, NoOne(ALLIES, &[HpWithin(Share::ThreeQuarters)])),
    (103, Some(ALLIES, &[HpWithin(Share::Half)])),
    (104, Some(ALLIES, &[HpWithin(Share::Quarter)])),
    (105, Some(ALLIES, &[HpWithin(Share::Tenth)])),
    (106, Condition::Frail),
    (107, NoOne(ALLIES, &[ManaWithin(Share::ThreeQuarters)])),
    (109, Condition::EvenDefenseOfAnAlly),
    (110, NoOne(ALLIES, &[Knows(OWN_POWERS)])),
    (112, Condition::AlliesResistBreaths),
    (234, all(ALLIES, &[Fact::Unhurt])),
    (235, Some(ALLIES, &[Under(Effect::Regeneration)])),
    (
        236,
        Both(
            &Some(ALLIES, &[Under(Effect::Poison)]),
            &NoOne(ALLIES, CASTER),
        ),
    ),
    (237, Doomed(Edge::Low)),
    (238, Doomed(Edge::High)),
    (239, Threatened(Edge::Low)),
    (240, Threatened(Edge::High)),
    (244, NoOne(ALLIES, &[DAZED])),
    (269, Condition::AlliesLackResistances),
    (271, Some(ALLIES, &[Under(Effect::WeakenedResistance)])),
    (273, NoOne(ALLIES, &[Knows(REVIVING)])),
    (274, NoOne(ALLIES, &[Knows(HEALING)])),
    (278, Some(ALLIES, &[Fact::PoisonLooms])),
    (281, MoreThan(1, ALLIES, &[HpWithin(Share::Half)])),
    (293, Condition::HealsTooLittle),
    (
        296,
        Both(
            &Some(ALLIES, &[Under(Effect::Paralysis)]),
            &Some(ALLIES, CASTER),
        ),
    ),
    (297, MoreThan(1, ALLIES, &[HpWithin(Share::AllButAQuarter)])),
];
