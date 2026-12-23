use super::super::keys::{
    ATTACK, HARDY_STRIKER, HP, LEAST_HP, MP, RICH_SAGE, TENSION, TIER, WISDOM,
};
use super::super::plan::{Need, Term, anyone, bit, free_of, least};
use super::{
    AFFECTED, CHARM_REST, CLEAR, DAZED, DRAIN_REST, MIRROR, NUMB, Routine, SPELL_REST, VEIL, foes,
    foes_or_anyone,
};
use crate::effects::Effect;
use crate::skill::Flags;

pub(super) const ROUTINES: &[Routine] = &[
    (
        18,
        foes(
            &[
                free_of(CLEAR | bit(Effect::Confusion))
                    .needing(AFFECTED)
                    .by(&[TIER, TENSION, HP]),
                anyone(),
            ],
            &[],
        ),
    ),
    (
        19,
        foes(
            &[
                free_of(CLEAR | DAZED | NUMB).needing(AFFECTED).by(&[
                    TIER,
                    TENSION,
                    HARDY_STRIKER,
                    ATTACK,
                ]),
                anyone(),
            ],
            &[],
        ),
    ),
    (
        55,
        foes_or_anyone(&[free_of(VEIL).needing(&[Need::Soft]).by(&[TIER])], true),
    ),
    (
        56,
        foes(
            &[
                free_of(CLEAR | NUMB).needing(AFFECTED).by(&[TIER]),
                free_of(CLEAR).needing(AFFECTED).by(&[TIER]),
            ],
            SPELL_REST,
        ),
    ),
    (
        58,
        foes(
            &[
                free_of(VEIL)
                    .needing(&[Need::Mana, Need::Soft])
                    .by(&[TIER, MP]),
                free_of(VEIL).needing(&[Need::Soft]),
                anyone().needing(&[Need::Mana, Need::Soft]),
                free_of(VEIL).needing(&[Need::Mana]),
            ],
            &[],
        ),
    ),
    (
        59,
        foes(
            &[free_of(CLEAR)
                .needing(&[Need::Affected, Need::Mana])
                .by(&[TIER, MP])],
            DRAIN_REST,
        ),
    ),
    (
        60,
        foes(
            &[free_of(CLEAR)
                .needing(&[Need::Affected, Need::Mana])
                .by(&[TIER, least(Term::ManaAfterDrain).starting_at(999)])],
            DRAIN_REST,
        ),
    ),
    (
        61,
        foes(
            &[
                free_of(VEIL)
                    .needing(&[Need::Mana, Need::Soft])
                    .by(&[TIER, RICH_SAGE, WISDOM]),
                free_of(VEIL).needing(&[Need::Soft]),
                anyone().needing(&[Need::Mana, Need::Soft]),
                free_of(VEIL)
                    .needing(&[Need::Mana])
                    .by(&[TIER, RICH_SAGE, WISDOM]),
            ],
            &[],
        ),
    ),
    (
        62,
        foes(
            &[
                free_of(CLEAR | NUMB | bit(Effect::SpellSeal))
                    .needing(&[Need::Affected, Need::Mana])
                    .by(&[TIER, RICH_SAGE, WISDOM]),
                free_of(CLEAR)
                    .needing(AFFECTED)
                    .by(&[TIER, RICH_SAGE, WISDOM]),
            ],
            SPELL_REST,
        ),
    ),
    (
        63,
        foes(
            &[
                free_of(CLEAR | DAZED | NUMB | bit(Effect::SpellSeal))
                    .needing(&[Need::Affected, Need::Mana, Need::SkillWith(Flags::SPELL)])
                    .by(&[TIER, RICH_SAGE, WISDOM]),
                free_of(CLEAR)
                    .needing(&[Need::Affected, Need::SkillWith(Flags::SPELL)])
                    .by(&[TIER, RICH_SAGE, WISDOM]),
                free_of(CLEAR).needing(AFFECTED),
                free_of(MIRROR).needing(&[Need::Affected, Need::SkillWith(Flags::SPELL)]),
                free_of(VEIL).needing(&[Need::Affected, Need::SkillWith(Flags::SPELL)]),
                free_of(CLEAR).needing(&[Need::SkillWith(Flags::SPELL)]),
            ],
            &[],
        ),
    ),
    (
        64,
        foes(
            &[
                free_of(CLEAR | NUMB).needing(AFFECTED).by(&[TIER, ATTACK]),
                free_of(CLEAR).needing(AFFECTED).by(&[TIER, ATTACK]),
            ],
            CHARM_REST,
        ),
    ),
    (
        65,
        foes(
            &[
                free_of(CLEAR | DAZED | NUMB)
                    .needing(AFFECTED)
                    .by(&[TIER, ATTACK, LEAST_HP]),
                free_of(CLEAR)
                    .needing(AFFECTED)
                    .by(&[TIER, ATTACK, LEAST_HP]),
            ],
            CHARM_REST,
        ),
    ),
];
