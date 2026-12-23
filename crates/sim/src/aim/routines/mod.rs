mod ailments;
mod blows;
mod dances;
mod drops;
mod hunts;
mod raises;
mod riders;
mod spells;
mod wards;

use super::plan::{
    Camp, Need, Nursing, Otherwise, Pass, Plan, Search, Thirst, anyone, bit, free_of, under,
};
use crate::effects::Effect;

pub(super) const ROUTINE_COUNT: u8 = 149;

type Routine = (u8, Plan);

const VEIL: u32 = bit(Effect::Shroud);
const COUNTER: u32 = bit(Effect::PhysicalCounter);
const MIRROR: u32 = bit(Effect::SpellMirror);
const WARD: u32 = bit(Effect::ActionWard);
const BRACED: u32 = bit(Effect::Guard) | bit(Effect::Bulwark);
const NUMB: u32 = bit(Effect::Paralysis);
const ASLEEP: u32 = bit(Effect::Sleep);
const DAZED: u32 = ASLEEP | bit(Effect::Pinned) | bit(Effect::Stun) | bit(Effect::Confusion);
const POISON: u32 = bit(Effect::Poison);
const OPEN: u32 = VEIL | COUNTER;
const CLEAR: u32 = VEIL | MIRROR;
const READY: u32 = OPEN | BRACED | NUMB;
const ALERT: u32 = READY | WARD | DAZED;

const VEILED: Pass = under(Effect::Shroud);
const COUNTERING: Pass = under(Effect::PhysicalCounter);
const MIRRORED: Pass = under(Effect::SpellMirror);
const WARDED: Pass = under(Effect::ActionWard);
const PARALYSED: Pass = under(Effect::Paralysis);
const AFFECTED: &[Need] = &[Need::Affected];

const BLOW_REST: &[Pass] = &[
    free_of(COUNTER).needing(AFFECTED),
    free_of(OPEN),
    free_of(VEIL).needing(AFFECTED),
];
const SHIELDED_REST: &[Pass] = &[VEILED, COUNTERING];
const PLAIN_REST: &[Pass] = &[anyone().needing(AFFECTED), free_of(VEIL)];
const SPELL_REST: &[Pass] = &[
    free_of(MIRROR).needing(AFFECTED),
    free_of(VEIL).needing(AFFECTED),
    free_of(CLEAR),
];
const CHARM_REST: &[Pass] = &[
    free_of(VEIL).needing(AFFECTED),
    free_of(MIRROR).needing(AFFECTED),
    free_of(CLEAR),
];
const HUNT_REST: &[Pass] = &[free_of(COUNTER), free_of(VEIL)];
const WARD_REST: &[Pass] = &[free_of(OPEN), free_of(COUNTER | WARD), free_of(VEIL | WARD)];
const WARD_BLOW_REST: &[Pass] = &[
    free_of(OPEN).needing(AFFECTED),
    free_of(COUNTER | WARD).needing(AFFECTED),
    free_of(OPEN | WARD),
    free_of(VEIL | WARD).needing(AFFECTED),
];
const DRAIN_REST: &[Pass] = &[
    free_of(CLEAR).needing(AFFECTED),
    free_of(VEIL).needing(&[Need::Affected, Need::Mana]),
    free_of(MIRROR).needing(&[Need::Affected, Need::Mana]),
    free_of(CLEAR).needing(&[Need::Mana]),
];
const POISON_REST: &[Pass] = &[
    free_of(OPEN | WARD).needing(&[Need::Affected, Need::NoVenom]),
    free_of(OPEN | WARD).needing(&[Need::Affected, Need::NoMildPoison]),
    free_of(OPEN | POISON).needing(AFFECTED),
    free_of(COUNTER | WARD | POISON).needing(AFFECTED),
    free_of(OPEN | WARD | POISON),
    free_of(VEIL | WARD | POISON).needing(AFFECTED),
];
const SHREWD_REST: &[Pass] = &[
    free_of(OPEN | WARD | NUMB).needing(AFFECTED),
    free_of(OPEN | WARD | ASLEEP).needing(AFFECTED),
    free_of(OPEN | NUMB | ASLEEP).needing(AFFECTED),
    free_of(COUNTER | WARD | NUMB | ASLEEP).needing(AFFECTED),
    free_of(OPEN | WARD | NUMB | ASLEEP),
    free_of(VEIL | WARD | NUMB | ASLEEP).needing(AFFECTED),
];

const SIMPLE: &[Routine] = &[
    (0, Plan::Itself),
    (1, Plan::FirstUp(Camp::Foes)),
    (2, Plan::FirstUp(Camp::Foes)),
    (3, Plan::AnyoneElse),
    (5, Plan::FirstUp(Camp::Allies)),
    (6, Plan::FirstUp(Camp::Foes)),
    (7, Plan::FirstUp(Camp::Allies)),
    (8, Plan::FirstPresent),
    (9, Plan::Itself),
    (10, Plan::RandomUp(Camp::Allies)),
    (11, Plan::RandomUp(Camp::Foes)),
    (12, Plan::Weakest { exposed: true }),
    (17, Plan::Doomed),
    (20, Plan::Nurse(Nursing::Plain)),
    (21, Plan::Nurse(Nursing::Frail)),
    (22, Plan::Nurse(Nursing::Exposed)),
    (23, Plan::Mana(Thirst::Lowest)),
    (24, Plan::Mana(Thirst::Spending)),
    (25, Plan::Mana(Thirst::Emptiest)),
    (26, Plan::RandomFallen),
    (28, Plan::RandomPoisoned),
    (29, Plan::Poisoned { share_first: true }),
    (30, Plan::Poisoned { share_first: false }),
    (143, Plan::FirstOtherPresent),
    (144, Plan::Hurtable),
    (145, Plan::Weakest { exposed: false }),
];
const SAME_AS: &[(u8, u8)] = &[
    (57, 19),
    (81, 17),
    (82, 78),
    (83, 79),
    (92, 78),
    (93, 79),
    (106, 55),
    (116, 55),
    (119, 40),
];
const SWINGS: &[(u8, u8)] = &[(138, 144), (139, 12), (140, 13), (141, 14)];

const fn foes(passes: &'static [Pass], rest: &'static [Pass]) -> Plan {
    searched(Camp::Foes, passes, rest, Otherwise::Nobody)
}

const fn foes_or_anyone(passes: &'static [Pass], counted: bool) -> Plan {
    searched(Camp::Foes, passes, &[], Otherwise::Anyone { counted })
}

const fn allies(passes: &'static [Pass]) -> Plan {
    allies_or(passes, Otherwise::Itself)
}

const fn allies_or(passes: &'static [Pass], otherwise: Otherwise) -> Plan {
    searched(Camp::Allies, passes, &[], otherwise)
}

const fn fallen(passes: &'static [Pass]) -> Plan {
    searched(Camp::Fallen, passes, &[], Otherwise::Itself)
}

const fn searched(
    camp: Camp,
    passes: &'static [Pass],
    rest: &'static [Pass],
    otherwise: Otherwise,
) -> Plan {
    Plan::Search(Search {
        camp,
        passes,
        rest,
        otherwise,
    })
}

fn renamed(names: &[(u8, u8)], routine: u8) -> Option<u8> {
    let mut found = names.iter().filter(|(name, _)| *name == routine);
    found.next().map(|&(_, other)| other)
}

pub(super) fn swung(routine: u8) -> Option<u8> {
    renamed(SWINGS, routine)
}

pub(super) fn plan(routine: u8) -> Plan {
    let routine = renamed(SAME_AS, routine).unwrap_or(routine);
    [
        SIMPLE,
        blows::ROUTINES,
        ailments::ROUTINES,
        dances::ROUTINES,
        drops::ROUTINES,
        hunts::ROUTINES,
        raises::ROUTINES,
        riders::ROUTINES,
        spells::ROUTINES,
        wards::ROUTINES,
    ]
    .into_iter()
    .flatten()
    .find(|(known, _)| *known == routine)
    .map_or(Plan::Unruled, |&(_, plan)| plan)
}
