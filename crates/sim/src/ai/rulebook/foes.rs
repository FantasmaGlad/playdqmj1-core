use super::super::condition::Condition::{Both, Exactly, Fells, MoreThan, NoOne, Some};
use super::super::condition::{Condition, SideShield};
use super::super::fact::Fact;
use super::super::fact::Fact::{
    AnyOf, AtLeast, AtMost, Endowed, Family, Knows, StageOver, StageUnder, TierUnder, Under,
};
use super::terms::{DAZED, FOES, HIGHEST, Rule, all, resistant_to_skill};
use crate::effects::Effect;
use crate::gauge::Gauge;
use crate::spec::Traits;
use crate::state::StatKind::{Agility, Attack, Defense, Wisdom};

pub const FOE_RULES: &[Rule] = &[
    (116, Condition::FoesOnly(SideShield::Headwind)),
    (117, all(FOES, &[Under(Effect::ActionWard)])),
    (118, all(FOES, &[Under(Effect::Shroud)])),
    (119, all(FOES, &[Under(Effect::SpellMirror)])),
    (120, Some(FOES, &[Under(Effect::SpellMirror)])),
    (121, all(FOES, &[Under(Effect::PhysicalCounter)])),
    (122, Some(FOES, &[Under(Effect::PhysicalCounter)])),
    (126, all(FOES, &[Under(Effect::SpellSeal)])),
    (128, all(FOES, &[Under(Effect::BreathSeal)])),
    (129, all(FOES, &[Under(Effect::DanceSeal)])),
    (130, all(FOES, &[Under(Effect::CriticalWard)])),
    (131, all(FOES, &[Under(Effect::Paralysis)])),
    (132, all(FOES, &[Under(Effect::Sleep)])),
    (133, all(FOES, &[DAZED])),
    (134, all(FOES, &[Under(Effect::Confusion)])),
    (135, all(FOES, &[Under(Effect::Stun)])),
    (136, all(FOES, &[Under(Effect::Pinned)])),
    (
        137,
        all(
            FOES,
            &[AnyOf(&[Under(Effect::Pinned), Under(Effect::Stun)])],
        ),
    ),
    (
        138,
        all(
            FOES,
            &[AnyOf(&[
                Under(Effect::Stun),
                Under(Effect::Sleep),
                Under(Effect::Paralysis),
                Under(Effect::Shroud),
                Under(Effect::Confusion),
            ])],
        ),
    ),
    (141, all(FOES, &[Fact::Venomous])),
    (142, all(FOES, &[Under(Effect::Poison)])),
    (143, all(FOES, &[Under(Effect::Blindness)])),
    (144, all(FOES, &[Under(Effect::BreathSeal)])),
    (145, all(FOES, &[Under(Effect::WeakenedResistance)])),
    (147, NoOne(FOES, &[Under(Effect::BreathBarrier)])),
    (148, Some(FOES, &[StageOver(Attack, 0)])),
    (149, NoOne(FOES, &[StageUnder(Attack, 0)])),
    (
        150,
        Some(
            FOES,
            &[AnyOf(&[
                StageOver(Defense, 0),
                AtLeast(Gauge::Defense, HIGHEST),
            ])],
        ),
    ),
    (
        151,
        Some(
            FOES,
            &[AnyOf(&[StageUnder(Defense, 0), AtMost(Gauge::Defense, 1)])],
        ),
    ),
    (
        152,
        Some(
            FOES,
            &[AnyOf(&[
                StageOver(Agility, 0),
                AtLeast(Gauge::Agility, HIGHEST),
            ])],
        ),
    ),
    (
        153,
        Some(
            FOES,
            &[AnyOf(&[StageUnder(Agility, 0), AtMost(Gauge::Agility, 0)])],
        ),
    ),
    (
        154,
        Some(
            FOES,
            &[AnyOf(&[
                StageOver(Wisdom, 0),
                AtLeast(Gauge::Wisdom, HIGHEST),
            ])],
        ),
    ),
    (
        155,
        Some(
            FOES,
            &[AnyOf(&[StageUnder(Wisdom, 0), AtMost(Gauge::Wisdom, 0)])],
        ),
    ),
    (156, Condition::FoesOnly(SideShield::Interceptor)),
    (157, Some(FOES, &[Under(Effect::DeepBreath)])),
    (159, Some(FOES, &[Knows(&[(81, 81)]), Fact::ManaFellsOwn])),
    (160, Exactly(1, FOES, &[])),
    (161, Both(&Exactly(1, FOES, &[]), &Fells(0))),
    (162, MoreThan(1, FOES, &[])),
    (164, Condition::WithinBlows(400)),
    (165, Condition::WithinBlows(80)),
    (166, Condition::Fragile),
    (167, NoOne(FOES, &[AtLeast(Gauge::Mp, 1)])),
    (168, Condition::MeanIsOne(Gauge::Defense)),
    (170, Condition::MeanIsOne(Gauge::Wisdom)),
    (171, Condition::Sturdy),
    (172, Condition::Slower),
    (173, Condition::HitHard),
    (175, resistant_to_skill(2)),
    (176, resistant_to_skill(4)),
    (177, Some(FOES, &[TierUnder(1)])),
    (179, Some(FOES, &[Fact::Unaffected])),
    (181, Some(FOES, &[Family(2)])),
    (182, Some(FOES, &[Family(8)])),
    (183, Some(FOES, &[Endowed(Traits::METAL_BODY)])),
];
