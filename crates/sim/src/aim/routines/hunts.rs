use super::super::keys::{ATTACK, BULKY_STRIKER, MAX_HP, REMNANT_FROM_ZERO};
use super::super::plan::{Prize, free_of};
use super::{ALERT, COUNTER, HUNT_REST, OPEN, READY, Routine, VEIL, WARD, WARD_REST, foes};

pub(super) const ROUTINES: &[Routine] = &[
    (
        70,
        foes(
            &[
                free_of(OPEN)
                    .by(&[REMNANT_FROM_ZERO])
                    .before_check()
                    .prizing(Prize::Metal),
                free_of(COUNTER)
                    .by(&[REMNANT_FROM_ZERO])
                    .before_check()
                    .prizing(Prize::Metal),
                free_of(VEIL)
                    .by(&[REMNANT_FROM_ZERO])
                    .before_check()
                    .prizing(Prize::Metal),
            ],
            &[],
        ),
    ),
    (
        71,
        foes(
            &[
                free_of(READY)
                    .by(&[REMNANT_FROM_ZERO])
                    .before_check()
                    .prizing(Prize::Metal),
                free_of(OPEN)
                    .by(&[REMNANT_FROM_ZERO])
                    .before_check()
                    .prizing(Prize::Metal),
                free_of(COUNTER)
                    .by(&[REMNANT_FROM_ZERO])
                    .before_check()
                    .prizing(Prize::Metal),
                free_of(VEIL)
                    .by(&[REMNANT_FROM_ZERO])
                    .before_check()
                    .prizing(Prize::Metal),
            ],
            &[],
        ),
    ),
    (
        72,
        foes(
            &[
                free_of(ALERT)
                    .by(&[REMNANT_FROM_ZERO, MAX_HP])
                    .before_check()
                    .prizing(Prize::Metal),
                free_of(OPEN | WARD)
                    .by(&[REMNANT_FROM_ZERO, MAX_HP])
                    .before_check()
                    .prizing(Prize::Metal),
            ],
            WARD_REST,
        ),
    ),
    (
        73,
        foes(
            &[free_of(OPEN)
                .by(&[REMNANT_FROM_ZERO])
                .before_check()
                .prizing(Prize::Family)],
            HUNT_REST,
        ),
    ),
    (
        74,
        foes(
            &[
                free_of(READY)
                    .by(&[REMNANT_FROM_ZERO, MAX_HP])
                    .before_check()
                    .prizing(Prize::KillThenFamily),
                free_of(OPEN)
                    .by(&[REMNANT_FROM_ZERO, MAX_HP])
                    .before_check()
                    .prizing(Prize::KillThenFamily),
            ],
            HUNT_REST,
        ),
    ),
    (
        75,
        foes(
            &[
                free_of(ALERT)
                    .by(&[REMNANT_FROM_ZERO, BULKY_STRIKER, ATTACK])
                    .before_check()
                    .prizing(Prize::KillThenFamily),
                free_of(OPEN | WARD)
                    .by(&[REMNANT_FROM_ZERO, BULKY_STRIKER, ATTACK])
                    .before_check()
                    .prizing(Prize::KillThenFamily),
            ],
            WARD_REST,
        ),
    ),
];
