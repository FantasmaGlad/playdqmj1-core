use crate::effects::Effect;
use crate::gauge::Gauge;
use crate::state::StatKind;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Camp {
    Allies,
    Fallen,
    Foes,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Plan {
    Itself,
    FirstUp(Camp),
    FirstPresent,
    FirstOtherPresent,
    AnyoneElse,
    RandomUp(Camp),
    RandomFallen,
    RandomPoisoned,
    Hurtable,
    Unruled,
    Weakest { exposed: bool },
    Doomed,
    Nurse(Nursing),
    Mana(Thirst),
    Poisoned { share_first: bool },
    Search(Search),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Nursing {
    Plain,
    Frail,
    Exposed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Thirst {
    Lowest,
    Spending,
    Emptiest,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Search {
    pub camp: Camp,
    pub passes: &'static [Pass],
    pub rest: &'static [Pass],
    pub otherwise: Otherwise,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Otherwise {
    Nobody,
    Itself,
    Anyone { counted: bool },
}

pub(super) const fn bit(effect: Effect) -> u32 {
    1 << effect.as_u8()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Pass {
    pub free_of: u32,
    pub under: Option<Effect>,
    pub needs: &'static [Need],
    pub keys: &'static [Key],
    pub foresight: Foresight,
    pub prize: Prize,
    pub lure: Lure,
    pub tosses: bool,
}

pub(super) const fn free_of(effects: u32) -> Pass {
    Pass {
        free_of: effects,
        under: None,
        needs: &[],
        keys: &[],
        foresight: Foresight::Blind,
        prize: Prize::Nothing,
        lure: Lure::Nothing,
        tosses: true,
    }
}

pub(super) const fn anyone() -> Pass {
    free_of(0)
}

pub(super) const fn under(effect: Effect) -> Pass {
    Pass {
        under: Some(effect),
        ..free_of(0)
    }
}

impl Pass {
    pub const fn needing(self, needs: &'static [Need]) -> Self {
        Self { needs, ..self }
    }

    pub const fn by(self, keys: &'static [Key]) -> Self {
        Self { keys, ..self }
    }

    pub const fn foreseeing(self, foresight: Foresight) -> Self {
        Self { foresight, ..self }
    }

    pub const fn after_check(self) -> Self {
        self.foreseeing(Foresight::AfterCheck)
    }

    pub const fn before_check(self) -> Self {
        self.foreseeing(Foresight::BeforeCheck)
    }

    pub const fn both_bounds(self) -> Self {
        self.foreseeing(Foresight::BothBounds)
    }

    pub const fn prizing(self, prize: Prize) -> Self {
        Self { prize, ..self }
    }

    pub const fn lured_by(self, lure: Lure) -> Self {
        Self { lure, ..self }
    }

    pub const fn first_met(self) -> Self {
        Self {
            tosses: false,
            ..self
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Foresight {
    Blind,
    AfterCheck,
    BeforeCheck,
    BothBounds,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Need {
    Affected,
    Unaffected,
    Soft,
    Mana,
    Raisable(StatKind),
    Lowerable(StatKind),
    Lowered,
    Above(Gauge, i32),
    Below(Gauge, i32),
    WiseSkill,
    NoWiseSkill,
    SkillWith(u32),
    BarrierRoom,
    NoMildPoison,
    NoVenom,
    Survives,
    Harmed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Prize {
    Nothing,
    Kill { skipped: usize },
    Metal,
    Family,
    KillThenFamily,
    DeepBreath,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Lure {
    Nothing,
    Interceptor,
    Breather,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Term {
    Of(Gauge),
    Twice(Gauge, Gauge),
    Tier,
    Tension,
    Remnant,
    RawRemnant,
    TwiceDefenseAndRemnant,
    TwiceDefenseAndAttacked,
    StagedAttack,
    TwiceStagedAttackAndAgility,
    Attributes,
    AttributesAndTwiceHp,
    BreathTiers,
    WorstBreathTier,
    ManaAfterDrain,
    AttackIfMetal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Order {
    Most,
    Least,
    LeastFromZero,
    Same,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Key {
    pub term: Term,
    pub order: Order,
    pub start: i32,
}

pub(super) const fn most(term: Term) -> Key {
    Key {
        term,
        order: Order::Most,
        start: 0,
    }
}

pub(super) const fn least(term: Term) -> Key {
    Key {
        term,
        order: Order::Least,
        start: 9_999,
    }
}

impl Key {
    pub const fn starting_at(self, start: i32) -> Self {
        Self { start, ..self }
    }
}
