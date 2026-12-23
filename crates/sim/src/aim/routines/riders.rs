use super::super::keys::{
    AGILITY, ATTACK, HP, LEAST_HP, MOST_REMNANT, MP, QUICK_STRIKER, RICH_RUNNER, RICH_SURVIVOR,
    TIER,
};
use super::super::plan::{Lure, Need, Prize, Term, bit, free_of, most};
use super::{
    AFFECTED, ALERT, ASLEEP, BLOW_REST, COUNTER, NUMB, OPEN, POISON, POISON_REST, READY, Routine,
    SHREWD_REST, VEIL, WARD, foes,
};
use crate::effects::Effect;
use crate::skill::Flags;

pub(super) const ROUTINES: &[Routine] = &[
    (
        88,
        foes(
            &[
                free_of(READY | POISON)
                    .needing(AFFECTED)
                    .by(&[TIER, MOST_REMNANT])
                    .after_check(),
                free_of(OPEN | POISON)
                    .needing(AFFECTED)
                    .by(&[TIER, MOST_REMNANT])
                    .after_check(),
                free_of(OPEN).needing(&[Need::Affected, Need::NoVenom]),
                free_of(OPEN).needing(&[Need::Affected, Need::NoMildPoison]),
                free_of(COUNTER | POISON).needing(AFFECTED),
                free_of(VEIL | POISON)
                    .needing(AFFECTED)
                    .by(&[TIER, MOST_REMNANT])
                    .after_check(),
            ],
            &[],
        ),
    ),
    (
        89,
        foes(
            &[
                free_of(ALERT | POISON)
                    .needing(AFFECTED)
                    .by(&[TIER, most(Term::TwiceDefenseAndRemnant), HP])
                    .after_check(),
                free_of(OPEN | WARD | POISON)
                    .needing(AFFECTED)
                    .by(&[TIER, most(Term::TwiceDefenseAndRemnant), HP])
                    .after_check(),
            ],
            POISON_REST,
        ),
    ),
    (
        90,
        foes(
            &[
                free_of(READY)
                    .needing(&[Need::Affected, Need::NoVenom])
                    .by(&[TIER, MOST_REMNANT])
                    .after_check(),
                free_of(OPEN)
                    .needing(&[Need::Affected, Need::NoVenom])
                    .by(&[TIER, MOST_REMNANT])
                    .after_check(),
                free_of(OPEN).needing(AFFECTED),
                free_of(COUNTER).needing(&[Need::Affected, Need::NoVenom]),
                free_of(OPEN).needing(&[Need::NoVenom]),
                free_of(VEIL).needing(&[Need::Affected, Need::NoVenom]),
            ],
            &[],
        ),
    ),
    (
        91,
        foes(
            &[
                free_of(ALERT | POISON)
                    .needing(AFFECTED)
                    .by(&[TIER, most(Term::TwiceDefenseAndRemnant), HP])
                    .after_check(),
                free_of(OPEN | WARD | POISON)
                    .needing(AFFECTED)
                    .by(&[TIER, most(Term::TwiceDefenseAndRemnant), HP])
                    .after_check(),
            ],
            POISON_REST,
        ),
    ),
    (
        94,
        foes(
            &[
                free_of(READY).needing(AFFECTED).by(&[TIER, ATTACK]),
                free_of(OPEN).needing(AFFECTED).by(&[TIER, ATTACK]),
            ],
            BLOW_REST,
        ),
    ),
    (
        95,
        foes(
            &[
                free_of(ALERT)
                    .needing(AFFECTED)
                    .by(&[TIER, ATTACK, LEAST_HP]),
                free_of(OPEN | WARD | NUMB | ASLEEP)
                    .needing(AFFECTED)
                    .by(&[TIER, ATTACK, LEAST_HP]),
            ],
            SHREWD_REST,
        ),
    ),
    (
        102,
        foes(
            &[
                free_of(READY | bit(Effect::BreathSeal))
                    .needing(AFFECTED)
                    .by(&[TIER, MP])
                    .prizing(Prize::DeepBreath)
                    .lured_by(Lure::Interceptor),
                free_of(OPEN)
                    .needing(AFFECTED)
                    .by(&[TIER, MP])
                    .prizing(Prize::DeepBreath)
                    .lured_by(Lure::Interceptor),
            ],
            BLOW_REST,
        ),
    ),
    (
        103,
        foes(
            &[
                free_of(ALERT | bit(Effect::BreathSeal))
                    .needing(&[Need::Affected, Need::SkillWith(Flags::BREATH)])
                    .by(&[TIER, RICH_RUNNER, AGILITY])
                    .prizing(Prize::DeepBreath)
                    .lured_by(Lure::Interceptor),
                free_of(OPEN | WARD | NUMB | ASLEEP)
                    .needing(&[Need::Affected, Need::SkillWith(Flags::BREATH)])
                    .by(&[TIER, RICH_RUNNER, AGILITY])
                    .prizing(Prize::DeepBreath)
                    .lured_by(Lure::Interceptor),
                free_of(OPEN | WARD | NUMB)
                    .needing(&[Need::Affected, Need::SkillWith(Flags::BREATH)]),
                free_of(OPEN | WARD | ASLEEP)
                    .needing(&[Need::Affected, Need::SkillWith(Flags::BREATH)]),
                free_of(OPEN | WARD | NUMB | ASLEEP).needing(AFFECTED),
                free_of(OPEN | NUMB | ASLEEP)
                    .needing(&[Need::Affected, Need::SkillWith(Flags::BREATH)]),
                free_of(COUNTER | WARD | NUMB | ASLEEP)
                    .needing(&[Need::Affected, Need::SkillWith(Flags::BREATH)]),
                free_of(OPEN | WARD | NUMB | ASLEEP).needing(&[Need::SkillWith(Flags::BREATH)]),
                free_of(VEIL | WARD | NUMB | ASLEEP)
                    .needing(&[Need::Affected, Need::SkillWith(Flags::BREATH)]),
            ],
            &[],
        ),
    ),
    (
        104,
        foes(
            &[
                free_of(READY | bit(Effect::DanceSeal))
                    .needing(AFFECTED)
                    .by(&[TIER, MP]),
                free_of(OPEN).needing(AFFECTED).by(&[TIER, MP]),
            ],
            BLOW_REST,
        ),
    ),
    (
        105,
        foes(
            &[
                free_of(ALERT | bit(Effect::DanceSeal))
                    .needing(&[Need::Affected, Need::SkillWith(Flags::DANCE)])
                    .by(&[TIER, RICH_SURVIVOR, HP]),
                free_of(OPEN | WARD | NUMB | ASLEEP)
                    .needing(&[Need::Affected, Need::SkillWith(Flags::DANCE)])
                    .by(&[TIER, RICH_SURVIVOR, HP]),
                free_of(OPEN | WARD | NUMB)
                    .needing(&[Need::Affected, Need::SkillWith(Flags::DANCE)]),
                free_of(OPEN | WARD | ASLEEP)
                    .needing(&[Need::Affected, Need::SkillWith(Flags::DANCE)]),
                free_of(OPEN | WARD | NUMB | ASLEEP).needing(AFFECTED),
                free_of(OPEN | NUMB | ASLEEP)
                    .needing(&[Need::Affected, Need::SkillWith(Flags::DANCE)]),
                free_of(COUNTER | WARD | NUMB | ASLEEP)
                    .needing(&[Need::Affected, Need::SkillWith(Flags::DANCE)]),
                free_of(OPEN | WARD | NUMB | ASLEEP).needing(&[Need::SkillWith(Flags::DANCE)]),
                free_of(VEIL | WARD | NUMB | ASLEEP)
                    .needing(&[Need::Affected, Need::SkillWith(Flags::DANCE)]),
            ],
            &[],
        ),
    ),
    (
        107,
        foes(
            &[
                free_of(READY | bit(Effect::Blindness))
                    .needing(AFFECTED)
                    .by(&[TIER, ATTACK]),
                free_of(OPEN).needing(AFFECTED).by(&[TIER, ATTACK]),
            ],
            BLOW_REST,
        ),
    ),
    (
        108,
        foes(
            &[
                free_of(ALERT | bit(Effect::Blindness))
                    .needing(AFFECTED)
                    .by(&[TIER, QUICK_STRIKER, AGILITY]),
                free_of(OPEN | WARD | NUMB | ASLEEP).needing(AFFECTED).by(&[
                    TIER,
                    QUICK_STRIKER,
                    AGILITY,
                ]),
            ],
            SHREWD_REST,
        ),
    ),
];
