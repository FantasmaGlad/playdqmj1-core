use super::super::keys::{
    ATTACK, BULKY_STRIKER, BULKY_WALL, DEFENSE, MAX_HP, RAW_REMNANT, REMNANT,
};
use super::super::plan::{Need, anyone, free_of};
use super::{
    AFFECTED, ALERT, BRACED, CLEAR, COUNTER, COUNTERING, DAZED, MIRRORED, NUMB, OPEN, READY,
    Routine, SHIELDED_REST, VEIL, VEILED, WARD, WARDED, foes,
};

pub(super) const ROUTINES: &[Routine] = &[
    (
        13,
        foes(
            &[
                free_of(READY).by(&[REMNANT, MAX_HP]).before_check(),
                free_of(OPEN).by(&[REMNANT, MAX_HP]).before_check(),
            ],
            SHIELDED_REST,
        ),
    ),
    (
        14,
        foes(
            &[
                free_of(ALERT)
                    .by(&[REMNANT, BULKY_STRIKER, ATTACK])
                    .after_check(),
                free_of(OPEN | WARD)
                    .by(&[REMNANT, BULKY_STRIKER, ATTACK])
                    .after_check(),
                WARDED.by(&[REMNANT, BULKY_STRIKER, ATTACK]).after_check(),
                VEILED.by(&[REMNANT, BULKY_STRIKER, ATTACK]).after_check(),
                COUNTERING
                    .by(&[REMNANT, BULKY_STRIKER, ATTACK])
                    .after_check(),
            ],
            &[],
        ),
    ),
    (
        15,
        foes(
            &[
                free_of(CLEAR | BRACED | NUMB)
                    .needing(AFFECTED)
                    .by(&[REMNANT, MAX_HP])
                    .after_check(),
                free_of(CLEAR)
                    .needing(AFFECTED)
                    .by(&[REMNANT, MAX_HP])
                    .after_check(),
                VEILED.by(&[REMNANT, MAX_HP]).after_check(),
                MIRRORED.by(&[REMNANT, MAX_HP]).after_check(),
                anyone()
                    .needing(&[Need::Unaffected])
                    .by(&[REMNANT, MAX_HP])
                    .after_check(),
            ],
            &[],
        ),
    ),
    (
        16,
        foes(
            &[
                free_of(CLEAR | BRACED | DAZED | WARD | NUMB)
                    .needing(AFFECTED)
                    .by(&[REMNANT, BULKY_WALL, DEFENSE])
                    .after_check(),
                free_of(CLEAR | WARD)
                    .needing(AFFECTED)
                    .by(&[REMNANT, BULKY_WALL, DEFENSE])
                    .after_check(),
                WARDED.by(&[REMNANT, BULKY_WALL, DEFENSE]).after_check(),
                VEILED.by(&[REMNANT, BULKY_WALL, DEFENSE]).after_check(),
                MIRRORED.by(&[REMNANT, BULKY_WALL, DEFENSE]).after_check(),
                anyone()
                    .needing(&[Need::Unaffected])
                    .by(&[REMNANT, BULKY_WALL, DEFENSE])
                    .after_check(),
            ],
            &[],
        ),
    ),
    (
        142,
        foes(
            &[
                free_of(OPEN | WARD)
                    .needing(&[Need::Survives])
                    .both_bounds()
                    .first_met(),
                free_of(OPEN).before_check().first_met(),
            ],
            SHIELDED_REST,
        ),
    ),
    (
        146,
        foes(
            &[
                free_of(BRACED | VEIL | NUMB)
                    .needing(AFFECTED)
                    .by(&[RAW_REMNANT, MAX_HP])
                    .after_check(),
                free_of(BRACED | NUMB)
                    .by(&[RAW_REMNANT, MAX_HP])
                    .after_check(),
                VEILED,
                anyone().needing(&[Need::Unaffected]),
            ],
            &[],
        ),
    ),
    (
        147,
        foes(
            &[
                free_of(BRACED | DAZED | VEIL | WARD | NUMB)
                    .needing(AFFECTED)
                    .by(&[RAW_REMNANT, BULKY_STRIKER, ATTACK])
                    .after_check(),
                free_of(BRACED | DAZED | NUMB)
                    .needing(AFFECTED)
                    .by(&[RAW_REMNANT, BULKY_STRIKER, ATTACK])
                    .after_check(),
                WARDED,
                VEILED,
            ],
            &[],
        ),
    ),
    (
        148,
        foes(
            &[
                free_of(OPEN).after_check().first_met(),
                free_of(COUNTER),
                free_of(OPEN),
                free_of(VEIL),
            ],
            &[],
        ),
    ),
];
