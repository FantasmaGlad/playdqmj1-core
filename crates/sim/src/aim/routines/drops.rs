use super::super::keys::{
    AGILITY, ATTACK, DEFENSE, HP, MP, QUICK_STRIKER, RUNNER, SAGE, TIER, WALL, WISDOM,
};
use super::super::plan::{Need, Term, anyone, bit, free_of, most};
use super::{
    AFFECTED, ALERT, ASLEEP, BLOW_REST, CLEAR, DAZED, MIRRORED, NUMB, OPEN, PARALYSED, PLAIN_REST,
    READY, Routine, SHREWD_REST, SPELL_REST, VEIL, VEILED, WARD, foes, foes_or_anyone,
};
use crate::effects::Effect;
use crate::gauge::Gauge;
use crate::state::StatKind;

pub(super) const ROUTINES: &[Routine] = &[
    (
        34,
        foes_or_anyone(
            &[free_of(VEIL)
                .needing(&[Need::Lowerable(StatKind::Attack)])
                .by(&[TIER, most(Term::StagedAttack)])],
            true,
        ),
    ),
    (
        35,
        foes(
            &[
                free_of(CLEAR | NUMB | ASLEEP)
                    .needing(&[Need::Affected, Need::Lowerable(StatKind::Attack)])
                    .by(&[TIER, most(Term::StagedAttack)]),
                free_of(CLEAR | NUMB | ASLEEP)
                    .needing(&[Need::Affected, Need::Lowerable(StatKind::Attack)])
                    .by(&[TIER, most(Term::StagedAttack)]),
            ],
            SPELL_REST,
        ),
    ),
    (
        36,
        foes(
            &[
                free_of(CLEAR | NUMB | ASLEEP | bit(Effect::Pinned) | bit(Effect::Stun))
                    .needing(&[Need::Affected, Need::Lowerable(StatKind::Attack)])
                    .by(&[TIER, most(Term::TwiceStagedAttackAndAgility), AGILITY]),
                free_of(CLEAR).needing(AFFECTED).by(&[
                    TIER,
                    most(Term::TwiceStagedAttackAndAgility),
                    AGILITY,
                ]),
            ],
            SPELL_REST,
        ),
    ),
    (
        40,
        foes_or_anyone(
            &[free_of(VEIL)
                .needing(&[
                    Need::Soft,
                    Need::Above(Gauge::Defense, 1),
                    Need::Lowerable(StatKind::Defense),
                ])
                .by(&[TIER, DEFENSE])],
            true,
        ),
    ),
    (
        41,
        foes(
            &[
                free_of(CLEAR | bit(Effect::Pinned))
                    .needing(&[
                        Need::Above(Gauge::Defense, 1),
                        Need::Lowerable(StatKind::Defense),
                    ])
                    .by(&[TIER, DEFENSE]),
                free_of(CLEAR).needing(AFFECTED).by(&[TIER, DEFENSE]),
            ],
            SPELL_REST,
        ),
    ),
    (
        42,
        foes(
            &[
                free_of(CLEAR | bit(Effect::Pinned))
                    .needing(&[
                        Need::Affected,
                        Need::Above(Gauge::Defense, 1),
                        Need::Lowerable(StatKind::Defense),
                    ])
                    .by(&[TIER, WALL, HP]),
                free_of(CLEAR).needing(AFFECTED).by(&[TIER, WALL, HP]),
            ],
            SPELL_REST,
        ),
    ),
    (
        46,
        foes_or_anyone(
            &[free_of(VEIL)
                .needing(&[
                    Need::Soft,
                    Need::Above(Gauge::Agility, 0),
                    Need::Lowerable(StatKind::Agility),
                ])
                .by(&[TIER, AGILITY])],
            true,
        ),
    ),
    (
        47,
        foes(
            &[
                free_of(CLEAR | NUMB)
                    .needing(&[
                        Need::Affected,
                        Need::Above(Gauge::Agility, 0),
                        Need::Lowerable(StatKind::Agility),
                    ])
                    .by(&[TIER, AGILITY]),
                free_of(CLEAR | NUMB).needing(AFFECTED).by(&[TIER, AGILITY]),
                PARALYSED,
                VEILED,
                MIRRORED,
                anyone().needing(AFFECTED),
            ],
            &[],
        ),
    ),
    (
        48,
        foes(
            &[
                free_of(CLEAR | DAZED | NUMB)
                    .needing(&[
                        Need::Affected,
                        Need::Above(Gauge::Agility, 0),
                        Need::Lowerable(StatKind::Agility),
                    ])
                    .by(&[TIER, RUNNER, ATTACK]),
                free_of(CLEAR | NUMB | ASLEEP | bit(Effect::Confusion))
                    .needing(AFFECTED)
                    .by(&[TIER, RUNNER, ATTACK]),
                free_of(CLEAR).needing(AFFECTED).by(&[TIER, RUNNER, ATTACK]),
            ],
            SPELL_REST,
        ),
    ),
    (
        52,
        foes_or_anyone(
            &[free_of(VEIL)
                .needing(&[
                    Need::Soft,
                    Need::Above(Gauge::Wisdom, 0),
                    Need::Lowerable(StatKind::Wisdom),
                ])
                .by(&[TIER, WISDOM])],
            true,
        ),
    ),
    (
        53,
        foes(
            &[
                free_of(CLEAR | NUMB)
                    .needing(&[
                        Need::Affected,
                        Need::Above(Gauge::Wisdom, 0),
                        Need::Lowerable(StatKind::Wisdom),
                    ])
                    .by(&[TIER, WISDOM]),
                free_of(CLEAR | NUMB).needing(AFFECTED).by(&[TIER, WISDOM]),
                PARALYSED,
                VEILED,
                MIRRORED,
                anyone().needing(&[Need::Unaffected]),
            ],
            &[],
        ),
    ),
    (
        54,
        foes(
            &[
                free_of(CLEAR | DAZED | NUMB)
                    .needing(&[
                        Need::Affected,
                        Need::WiseSkill,
                        Need::Above(Gauge::Wisdom, 0),
                        Need::Lowerable(StatKind::Wisdom),
                    ])
                    .by(&[TIER, SAGE, MP]),
                free_of(CLEAR | NUMB | ASLEEP | bit(Effect::Confusion))
                    .needing(&[Need::Affected, Need::WiseSkill])
                    .by(&[TIER, SAGE, MP]),
                free_of(CLEAR)
                    .needing(&[Need::Affected, Need::WiseSkill])
                    .by(&[TIER, SAGE, MP]),
                anyone().needing(&[Need::NoWiseSkill]),
                VEILED,
                MIRRORED,
                anyone().needing(&[Need::Unaffected]),
            ],
            &[],
        ),
    ),
    (
        96,
        foes(
            &[
                free_of(READY)
                    .needing(&[Need::Affected, Need::Lowerable(StatKind::Attack)])
                    .by(&[TIER, ATTACK]),
                free_of(OPEN).needing(AFFECTED).by(&[TIER, ATTACK]),
            ],
            BLOW_REST,
        ),
    ),
    (
        97,
        foes(
            &[
                free_of(ALERT)
                    .needing(&[Need::Affected, Need::Lowerable(StatKind::Attack)])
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
    (
        98,
        foes(
            &[
                free_of(READY)
                    .needing(&[
                        Need::Affected,
                        Need::Above(Gauge::Agility, 0),
                        Need::Lowerable(StatKind::Agility),
                    ])
                    .by(&[TIER, AGILITY]),
                free_of(OPEN).needing(AFFECTED).by(&[TIER, AGILITY]),
            ],
            BLOW_REST,
        ),
    ),
    (
        99,
        foes(
            &[
                free_of(ALERT)
                    .needing(&[
                        Need::Affected,
                        Need::Above(Gauge::Agility, 0),
                        Need::Lowerable(StatKind::Agility),
                    ])
                    .by(&[TIER, RUNNER, ATTACK]),
                free_of(OPEN | WARD | NUMB | ASLEEP)
                    .needing(AFFECTED)
                    .by(&[TIER, RUNNER, ATTACK]),
            ],
            SHREWD_REST,
        ),
    ),
    (
        100,
        foes(
            &[
                free_of(READY)
                    .needing(&[
                        Need::Affected,
                        Need::Above(Gauge::Wisdom, 0),
                        Need::Lowerable(StatKind::Wisdom),
                    ])
                    .by(&[TIER, WISDOM]),
                free_of(OPEN).needing(AFFECTED).by(&[TIER, WISDOM]),
            ],
            BLOW_REST,
        ),
    ),
    (
        101,
        foes(
            &[
                free_of(ALERT)
                    .needing(&[
                        Need::Affected,
                        Need::WiseSkill,
                        Need::Above(Gauge::Wisdom, 0),
                        Need::Lowerable(StatKind::Wisdom),
                    ])
                    .by(&[TIER, SAGE, MP]),
                free_of(OPEN | WARD | NUMB | ASLEEP)
                    .needing(AFFECTED)
                    .by(&[TIER, SAGE, MP]),
            ],
            SHREWD_REST,
        ),
    ),
    (
        117,
        foes(
            &[
                free_of(VEIL)
                    .needing(&[Need::Affected, Need::Lowered])
                    .by(&[TIER, most(Term::Attributes), ATTACK]),
                free_of(VEIL)
                    .needing(AFFECTED)
                    .by(&[TIER, most(Term::Attributes), ATTACK]),
            ],
            PLAIN_REST,
        ),
    ),
    (
        118,
        foes(
            &[
                free_of(VEIL)
                    .needing(&[Need::Affected, Need::Lowered])
                    .by(&[TIER, most(Term::AttributesAndTwiceHp), ATTACK]),
                free_of(VEIL).needing(AFFECTED).by(&[
                    TIER,
                    most(Term::AttributesAndTwiceHp),
                    ATTACK,
                ]),
            ],
            PLAIN_REST,
        ),
    ),
];
