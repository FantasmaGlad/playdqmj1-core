use super::super::keys::{
    ANY_REMNANT, ATTACK, BULKY_STRIKER, DEFENSE, HARDY_STRIKER, HP, MAX_HP, MOST_REMNANT,
    REMNANT_FROM_ZERO, TENSION, TIER,
};
use super::super::plan::{Need, Prize, Term, free_of, most};
use super::{
    AFFECTED, ALERT, BLOW_REST, DAZED, HUNT_REST, OPEN, READY, Routine, SHIELDED_REST, WARD,
    WARD_BLOW_REST, WARD_REST, foes, foes_or_anyone,
};
use crate::gauge::Gauge;
use crate::state::StatKind;

pub(super) const ROUTINES: &[Routine] = &[
    (
        68,
        foes(
            &[
                free_of(READY)
                    .needing(AFFECTED)
                    .by(&[REMNANT_FROM_ZERO, MAX_HP])
                    .before_check(),
                free_of(OPEN)
                    .needing(AFFECTED)
                    .by(&[REMNANT_FROM_ZERO, MAX_HP])
                    .before_check(),
            ],
            BLOW_REST,
        ),
    ),
    (
        69,
        foes(
            &[
                free_of(ALERT)
                    .needing(AFFECTED)
                    .by(&[REMNANT_FROM_ZERO, BULKY_STRIKER, ATTACK])
                    .before_check()
                    .prizing(Prize::Kill { skipped: 0 }),
                free_of(OPEN | WARD)
                    .by(&[REMNANT_FROM_ZERO, BULKY_STRIKER, ATTACK])
                    .before_check()
                    .prizing(Prize::Kill { skipped: 0 }),
            ],
            WARD_REST,
        ),
    ),
    (
        76,
        foes(
            &[
                free_of(READY)
                    .needing(&[
                        Need::Affected,
                        Need::Above(Gauge::Defense, 1),
                        Need::Lowerable(StatKind::Defense),
                    ])
                    .by(&[TIER, DEFENSE]),
                free_of(OPEN).needing(AFFECTED).by(&[TIER, DEFENSE]),
            ],
            BLOW_REST,
        ),
    ),
    (
        77,
        foes(
            &[
                free_of(ALERT)
                    .needing(&[
                        Need::Affected,
                        Need::Above(Gauge::Defense, 1),
                        Need::Lowerable(StatKind::Defense),
                    ])
                    .by(&[TIER, most(Term::TwiceDefenseAndAttacked), HP]),
                free_of(OPEN | WARD).needing(AFFECTED).by(&[
                    TIER,
                    most(Term::TwiceDefenseAndAttacked),
                    HP,
                ]),
            ],
            WARD_BLOW_REST,
        ),
    ),
    (
        78,
        foes(
            &[
                free_of(READY)
                    .needing(AFFECTED)
                    .by(&[TIER, TENSION, HP])
                    .after_check()
                    .prizing(Prize::Kill { skipped: 1 }),
                free_of(OPEN)
                    .needing(AFFECTED)
                    .by(&[TIER, TENSION, HP])
                    .after_check()
                    .prizing(Prize::Kill { skipped: 1 }),
            ],
            BLOW_REST,
        ),
    ),
    (
        79,
        foes(
            &[
                free_of(ALERT)
                    .needing(AFFECTED)
                    .by(&[TIER, TENSION, HARDY_STRIKER, ATTACK])
                    .after_check()
                    .prizing(Prize::Kill { skipped: 1 }),
                free_of(OPEN | WARD)
                    .needing(AFFECTED)
                    .by(&[TIER, TENSION, HARDY_STRIKER, ATTACK])
                    .after_check()
                    .prizing(Prize::Kill { skipped: 1 }),
            ],
            WARD_BLOW_REST,
        ),
    ),
    (
        80,
        foes(
            &[
                free_of(READY | DAZED)
                    .by(&[REMNANT_FROM_ZERO, HARDY_STRIKER, ATTACK])
                    .after_check()
                    .prizing(Prize::Kill { skipped: 0 }),
                free_of(OPEN)
                    .by(&[REMNANT_FROM_ZERO, HARDY_STRIKER, ATTACK])
                    .after_check()
                    .prizing(Prize::Kill { skipped: 0 }),
            ],
            HUNT_REST,
        ),
    ),
    (
        84,
        foes(
            &[free_of(OPEN)
                .needing(&[Need::Harmed])
                .by(&[ANY_REMNANT])
                .both_bounds()],
            SHIELDED_REST,
        ),
    ),
    (
        85,
        foes(
            &[
                free_of(OPEN)
                    .needing(&[Need::Harmed, Need::Survives])
                    .by(&[ANY_REMNANT])
                    .both_bounds(),
                free_of(OPEN).by(&[ANY_REMNANT]).both_bounds(),
            ],
            SHIELDED_REST,
        ),
    ),
    (
        86,
        foes(
            &[
                free_of(OPEN | WARD)
                    .needing(&[Need::Harmed, Need::Survives])
                    .by(&[ANY_REMNANT])
                    .both_bounds(),
                free_of(OPEN).by(&[ANY_REMNANT]).both_bounds(),
            ],
            SHIELDED_REST,
        ),
    ),
    (
        87,
        foes_or_anyone(
            &[free_of(OPEN).by(&[TIER, MOST_REMNANT]).after_check()],
            false,
        ),
    ),
];
