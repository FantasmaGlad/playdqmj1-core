use super::super::keys::{
    AGILITY, ATTACK, BULKY_STRIKER, LEAST_AGILITY, LEAST_DEFENSE, LEAST_HP, LEAST_RICH_RUNNER,
    LEAST_RUNNER, LEAST_WALL, LEAST_WISDOM, MP, QUICK_STRIKER, SAME_METAL,
};
use super::super::plan::{Need, Otherwise, anyone, bit, free_of};
use super::{ASLEEP, CLEAR, DAZED, NUMB, Routine, VEIL, allies, allies_or, fallen};
use crate::effects::Effect;
use crate::gauge::Gauge;
use crate::state::StatKind;

pub(super) const ROUTINES: &[Routine] = &[
    (
        27,
        fallen(&[anyone().by(&[BULKY_STRIKER, SAME_METAL, ATTACK])]),
    ),
    (
        31,
        allies(&[free_of(VEIL)
            .needing(&[Need::Raisable(StatKind::Attack)])
            .by(&[ATTACK])]),
    ),
    (
        32,
        allies(&[
            free_of(CLEAR | NUMB)
                .needing(&[Need::Raisable(StatKind::Attack)])
                .by(&[ATTACK]),
            free_of(CLEAR | NUMB).by(&[ATTACK]),
        ]),
    ),
    (
        33,
        allies(&[
            free_of(CLEAR | DAZED | NUMB)
                .needing(&[Need::Raisable(StatKind::Attack)])
                .by(&[QUICK_STRIKER, AGILITY]),
            free_of(CLEAR | NUMB | ASLEEP | bit(Effect::Confusion)).by(&[QUICK_STRIKER, AGILITY]),
        ]),
    ),
    (
        37,
        allies(&[free_of(VEIL)
            .needing(&[
                Need::Below(Gauge::Defense, 999),
                Need::Raisable(StatKind::Defense),
            ])
            .by(&[LEAST_DEFENSE])]),
    ),
    (
        38,
        allies(&[
            free_of(CLEAR)
                .needing(&[
                    Need::Below(Gauge::Defense, 999),
                    Need::Raisable(StatKind::Defense),
                ])
                .by(&[LEAST_DEFENSE]),
            free_of(CLEAR).by(&[LEAST_DEFENSE]),
        ]),
    ),
    (
        39,
        allies(&[
            free_of(CLEAR)
                .needing(&[
                    Need::Below(Gauge::Defense, 999),
                    Need::Raisable(StatKind::Defense),
                ])
                .by(&[LEAST_WALL, LEAST_HP]),
            free_of(CLEAR).by(&[LEAST_WALL, LEAST_HP]),
        ]),
    ),
    (
        43,
        allies(&[free_of(VEIL)
            .needing(&[
                Need::Below(Gauge::Agility, 999),
                Need::Raisable(StatKind::Agility),
            ])
            .by(&[LEAST_AGILITY])]),
    ),
    (
        44,
        allies(&[
            free_of(CLEAR | NUMB)
                .needing(&[
                    Need::Below(Gauge::Agility, 999),
                    Need::Raisable(StatKind::Agility),
                ])
                .by(&[LEAST_AGILITY]),
            free_of(CLEAR | NUMB).by(&[LEAST_AGILITY]),
        ]),
    ),
    (
        45,
        allies(&[
            free_of(CLEAR | DAZED | NUMB)
                .needing(&[
                    Need::Below(Gauge::Agility, 999),
                    Need::Raisable(StatKind::Agility),
                ])
                .by(&[LEAST_RUNNER, ATTACK]),
            free_of(CLEAR | NUMB | ASLEEP | bit(Effect::Confusion)).by(&[LEAST_RUNNER, ATTACK]),
        ]),
    ),
    (
        49,
        allies_or(
            &[
                free_of(VEIL)
                    .needing(&[
                        Need::Below(Gauge::Wisdom, 999),
                        Need::Raisable(StatKind::Wisdom),
                        Need::WiseSkill,
                    ])
                    .by(&[LEAST_WISDOM, MP]),
                anyone(),
            ],
            Otherwise::Nobody,
        ),
    ),
    (
        50,
        allies(&[
            free_of(CLEAR | NUMB)
                .needing(&[
                    Need::Below(Gauge::Wisdom, 999),
                    Need::Raisable(StatKind::Wisdom),
                    Need::WiseSkill,
                ])
                .by(&[LEAST_WISDOM.starting_at(0), MP]),
            free_of(CLEAR | NUMB).by(&[LEAST_WISDOM.starting_at(0), MP]),
        ]),
    ),
    (
        51,
        allies(&[
            free_of(CLEAR | DAZED | NUMB)
                .needing(&[
                    Need::Below(Gauge::Wisdom, 999),
                    Need::Raisable(StatKind::Wisdom),
                    Need::WiseSkill,
                ])
                .by(&[LEAST_WISDOM, LEAST_RICH_RUNNER]),
            free_of(CLEAR | NUMB | ASLEEP | bit(Effect::Confusion))
                .needing(&[Need::WiseSkill])
                .by(&[LEAST_WISDOM, LEAST_RICH_RUNNER]),
        ]),
    ),
];
