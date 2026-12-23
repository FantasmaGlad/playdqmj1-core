use super::super::keys::{
    AGILITY, ATTACK, DEFENSE, HARDY_STRIKER, HARDY_WALL, HP, LEAST_HP, MP, RICH_RUNNER, TENSION,
    TIER,
};
use super::super::plan::{Lure, Need, Prize, Term, anyone, bit, free_of, least};
use super::{
    AFFECTED, ASLEEP, BLOW_REST, DAZED, NUMB, OPEN, PLAIN_REST, READY, Routine, VEIL, foes,
};
use crate::effects::Effect;
use crate::gauge::Gauge;
use crate::skill::Flags;

pub(super) const ROUTINES: &[Routine] = &[
    (
        109,
        foes(
            &[
                free_of(VEIL | NUMB)
                    .needing(AFFECTED)
                    .by(&[TIER, TENSION, HP]),
                free_of(VEIL).needing(AFFECTED).by(&[TIER, TENSION, HP]),
                free_of(VEIL),
                anyone().needing(AFFECTED),
            ],
            &[],
        ),
    ),
    (
        110,
        foes(
            &[
                free_of(DAZED | VEIL | NUMB).needing(AFFECTED).by(&[
                    TIER,
                    TENSION,
                    HARDY_STRIKER,
                    ATTACK,
                ]),
                free_of(VEIL)
                    .needing(AFFECTED)
                    .by(&[TIER, TENSION, HARDY_STRIKER, ATTACK]),
            ],
            PLAIN_REST,
        ),
    ),
    (
        111,
        foes(
            &[
                free_of(READY | DAZED).needing(AFFECTED).by(&[
                    TIER,
                    TENSION,
                    HARDY_STRIKER,
                    ATTACK,
                ]),
                free_of(OPEN)
                    .needing(AFFECTED)
                    .by(&[TIER, TENSION, HARDY_STRIKER, ATTACK]),
            ],
            BLOW_REST,
        ),
    ),
    (
        112,
        foes(
            &[
                free_of(VEIL)
                    .needing(&[Need::Affected, Need::Mana])
                    .by(&[TIER, MP]),
                free_of(VEIL).needing(AFFECTED),
                anyone().needing(&[Need::Affected, Need::Mana]),
                free_of(VEIL).needing(&[Need::Mana]),
            ],
            &[],
        ),
    ),
    (
        113,
        foes(
            &[
                free_of(VEIL)
                    .needing(&[Need::Affected, Need::Mana])
                    .by(&[TIER, least(Term::ManaAfterDrain).starting_at(0)]),
                free_of(VEIL).needing(AFFECTED),
                anyone().needing(&[Need::Affected, Need::Mana]),
                free_of(VEIL).needing(&[Need::Mana]),
            ],
            &[],
        ),
    ),
    (
        114,
        foes(
            &[free_of(VEIL | NUMB).needing(AFFECTED).by(&[TIER, ATTACK])],
            PLAIN_REST,
        ),
    ),
    (
        115,
        foes(
            &[free_of(DAZED | VEIL | NUMB)
                .needing(AFFECTED)
                .by(&[TIER, ATTACK, LEAST_HP])],
            PLAIN_REST,
        ),
    ),
    (
        120,
        foes(
            &[
                free_of(VEIL | NUMB | bit(Effect::Pinned))
                    .needing(&[Need::Affected, Need::Above(Gauge::Defense, 1)])
                    .by(&[TIER, TENSION, DEFENSE]),
                free_of(VEIL)
                    .needing(AFFECTED)
                    .by(&[TIER, TENSION, DEFENSE]),
            ],
            PLAIN_REST,
        ),
    ),
    (
        121,
        foes(
            &[
                free_of(VEIL | NUMB | ASLEEP | bit(Effect::Pinned) | bit(Effect::Confusion))
                    .needing(&[Need::Affected, Need::Above(Gauge::Defense, 1)])
                    .by(&[TIER, TENSION, DEFENSE]),
                free_of(VEIL)
                    .needing(AFFECTED)
                    .by(&[TIER, TENSION, HARDY_WALL, DEFENSE]),
            ],
            PLAIN_REST,
        ),
    ),
    (
        122,
        foes(
            &[
                free_of(VEIL | bit(Effect::BreathSeal))
                    .needing(AFFECTED)
                    .by(&[TIER, MP])
                    .prizing(Prize::DeepBreath)
                    .lured_by(Lure::Interceptor),
                free_of(VEIL)
                    .needing(AFFECTED)
                    .by(&[TIER, MP])
                    .lured_by(Lure::Breather),
            ],
            PLAIN_REST,
        ),
    ),
    (
        123,
        foes(
            &[
                free_of(VEIL | NUMB | ASLEEP | bit(Effect::Confusion) | bit(Effect::BreathSeal))
                    .needing(&[Need::Affected, Need::SkillWith(Flags::BREATH)])
                    .by(&[TIER, RICH_RUNNER, AGILITY])
                    .prizing(Prize::DeepBreath)
                    .lured_by(Lure::Interceptor),
                free_of(VEIL)
                    .needing(&[Need::Affected, Need::SkillWith(Flags::BREATH)])
                    .by(&[TIER, RICH_RUNNER, AGILITY])
                    .prizing(Prize::DeepBreath)
                    .lured_by(Lure::Interceptor),
                free_of(VEIL).needing(AFFECTED),
                anyone().needing(&[Need::Affected, Need::SkillWith(Flags::BREATH)]),
                free_of(VEIL).needing(&[Need::SkillWith(Flags::BREATH)]),
            ],
            &[],
        ),
    ),
];
