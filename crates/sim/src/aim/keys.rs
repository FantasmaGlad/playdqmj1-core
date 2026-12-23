use super::plan::{Key, Order, Term, least, most};
use crate::gauge::Gauge;

pub(super) const TIER: Key = least(Term::Tier).starting_at(99);
pub(super) const TENSION: Key = most(Term::Tension);
pub(super) const REMNANT: Key = least(Term::Remnant);
pub(super) const REMNANT_FROM_ZERO: Key = REMNANT.starting_at(0);
pub(super) const MOST_REMNANT: Key = most(Term::Remnant);
pub(super) const ANY_REMNANT: Key = MOST_REMNANT.starting_at(-999);
pub(super) const RAW_REMNANT: Key = Key {
    order: Order::LeastFromZero,
    ..least(Term::RawRemnant)
};
pub(super) const HP: Key = most(Term::Of(Gauge::Hp));
pub(super) const LEAST_HP: Key = least(Term::Of(Gauge::Hp)).starting_at(0);
pub(super) const MAX_HP: Key = most(Term::Of(Gauge::MaxHp));
pub(super) const MP: Key = most(Term::Of(Gauge::Mp));
pub(super) const ATTACK: Key = most(Term::Of(Gauge::Attack));
pub(super) const DEFENSE: Key = most(Term::Of(Gauge::Defense));
pub(super) const LEAST_DEFENSE: Key = least(Term::Of(Gauge::Defense)).starting_at(0);
pub(super) const AGILITY: Key = most(Term::Of(Gauge::Agility));
pub(super) const LEAST_AGILITY: Key = least(Term::Of(Gauge::Agility)).starting_at(0);
pub(super) const WISDOM: Key = most(Term::Of(Gauge::Wisdom));
pub(super) const LEAST_WISDOM: Key = least(Term::Of(Gauge::Wisdom));

pub(super) const BULKY_STRIKER: Key = most(Term::Twice(Gauge::MaxHp, Gauge::Attack));
pub(super) const HARDY_STRIKER: Key = most(Term::Twice(Gauge::Hp, Gauge::Attack));
pub(super) const QUICK_STRIKER: Key = most(Term::Twice(Gauge::Attack, Gauge::Agility));
pub(super) const BULKY_WALL: Key = most(Term::Twice(Gauge::MaxHp, Gauge::Defense));
pub(super) const HARDY_WALL: Key = most(Term::Twice(Gauge::Hp, Gauge::Defense));
pub(super) const WALL: Key = most(Term::Twice(Gauge::Defense, Gauge::Hp));
pub(super) const LEAST_WALL: Key = least(Term::Twice(Gauge::Defense, Gauge::Hp)).starting_at(0);
pub(super) const RUNNER: Key = most(Term::Twice(Gauge::Agility, Gauge::Attack));
pub(super) const LEAST_RUNNER: Key =
    least(Term::Twice(Gauge::Agility, Gauge::Attack)).starting_at(0);
pub(super) const SAGE: Key = most(Term::Twice(Gauge::Wisdom, Gauge::Mp));
pub(super) const RICH_SAGE: Key = most(Term::Twice(Gauge::Mp, Gauge::Wisdom));
pub(super) const RICH_RUNNER: Key = most(Term::Twice(Gauge::Mp, Gauge::Agility));
pub(super) const LEAST_RICH_RUNNER: Key =
    least(Term::Twice(Gauge::Mp, Gauge::Agility)).starting_at(0);
pub(super) const RICH_SURVIVOR: Key = most(Term::Twice(Gauge::Mp, Gauge::Hp));
pub(super) const SAME_METAL: Key = Key {
    order: Order::Same,
    ..most(Term::AttackIfMetal)
};
