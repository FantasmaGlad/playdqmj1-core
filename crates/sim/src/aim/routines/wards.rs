use super::super::keys::{AGILITY, ATTACK, LEAST_HP, QUICK_STRIKER};
use super::super::plan::{Need, Otherwise, Term, anyone, bit, free_of, least};
use super::{ASLEEP, CLEAR, MIRROR, NUMB, Routine, VEIL, allies_or, foes};
use crate::effects::Effect;

pub(super) const ROUTINES: &[Routine] = &[
    (
        66,
        allies_or(
            &[free_of(VEIL).by(&[least(Term::BreathTiers).starting_at(0)])],
            Otherwise::Anyone { counted: true },
        ),
    ),
    (
        67,
        allies_or(
            &[
                free_of(CLEAR).needing(&[Need::BarrierRoom]).by(&[
                    least(Term::BreathTiers).starting_at(0),
                    least(Term::WorstBreathTier).starting_at(0),
                    LEAST_HP,
                ]),
                free_of(CLEAR),
                free_of(VEIL).needing(&[Need::BarrierRoom]),
                free_of(MIRROR).needing(&[Need::BarrierRoom]),
            ],
            Otherwise::Nobody,
        ),
    ),
    (127, foes(&[free_of(VEIL).by(&[ATTACK]), anyone()], &[])),
    (
        128,
        foes(
            &[
                free_of(CLEAR | NUMB | bit(Effect::CriticalWard)).by(&[ATTACK]),
                free_of(CLEAR).by(&[ATTACK]),
                free_of(VEIL),
                free_of(MIRROR),
            ],
            &[],
        ),
    ),
    (
        129,
        foes(
            &[
                free_of(
                    CLEAR
                        | NUMB
                        | ASLEEP
                        | bit(Effect::Pinned)
                        | bit(Effect::Stun)
                        | bit(Effect::CriticalWard),
                )
                .by(&[QUICK_STRIKER, AGILITY]),
                free_of(CLEAR).by(&[QUICK_STRIKER, AGILITY]),
                free_of(MIRROR),
                free_of(MIRROR),
            ],
            &[],
        ),
    ),
];
