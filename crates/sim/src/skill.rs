use playdqmj1_formats::tables::skill::TokugiEntry;

use crate::family::Rule;

pub(crate) const GROUP_WEAPONS: core::ops::RangeInclusive<u8> = 125..=134;

pub(crate) struct Flags;

impl Flags {
    pub const PHYSICAL: u32 = 1;
    pub const SPELL: u32 = 1 << 1;
    pub const DANCE: u32 = 1 << 2;
    pub const BREATH: u32 = 1 << 3;
    pub const PRIORITY: u32 = 1 << 4;
    pub const CRITICAL: u32 = 1 << 5;
    pub const GUARDED: u32 = 1 << 6;
    pub const BARRED: u32 = 1 << 7;
    pub const NEEDS_SIGHT: u32 = 1 << 8;
    pub const DODGED: u32 = 1 << 9;
    pub const ATTACK_STAGE: u32 = 1 << 10;
    pub const SHROUDED: u32 = 1 << 11;
    pub const MIRRORED: u32 = 1 << 12;
    pub const WAKES: u32 = 1 << 13;
    pub const BULWARKED: u32 = 1 << 14;
    pub const EXPOSED: u32 = 1 << 16;
    pub const SIDE_SEALED: u32 = 1 << 18;
    pub const WARDED: u32 = 1 << 21;
    pub const MEMORABLE: u32 = 1 << 22;
    pub const COUNTERED: u32 = 1 << 23;
    pub const RIPOSTED: u32 = 1 << 24;
    pub const BRACED: u32 = 1 << 25;
}

pub(crate) struct WeaponFlags;

impl WeaponFlags {
    pub const FAMILY: u16 = 1 << 2;
    pub const METAL: u16 = 1 << 3;
    pub const ACTIVE: u16 = 1 << 4;
    pub const DRAIN: u16 = 1 << 8;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Scope {
    Single,
    Each,
    Side,
}

impl Scope {
    pub const fn from_raw(raw: u8) -> Self {
        match raw & 3 {
            1 => Self::Each,
            3 => Self::Side,
            _ => Self::Single,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TargetSide {
    Own,
    Ally,
    Foe,
    Either,
}

impl TargetSide {
    pub const fn from_raw(raw: u8) -> Self {
        match raw {
            1 => Self::Ally,
            2 => Self::Foe,
            3 => Self::Either,
            _ => Self::Own,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Skill {
    pub id: u8,
    pub rule: Option<Rule>,
    pub formula: u8,
    pub kind: u8,
    pub scope: Scope,
    pub spread: bool,
    pub restrictions: u8,
    pub aim: TargetSide,
    pub mp_cost: i16,
    pub enemy_power: (i16, i16),
    pub player_power: (i16, i16),
    pub wisdom: (i16, i16),
    pub variance: i16,
    pub element: u8,
    pub category: u8,
    pub enemy_category: u8,
    pub flags: u32,
    pub cap: u16,
    pub uses_tension: bool,
    pub level_bonus: bool,
    pub weapon_flags: u16,
    pub pace: u8,
}

impl Skill {
    pub fn new(id: u8, formula: u8, reach: u8, entry: TokugiEntry<'_>) -> Self {
        let tension = entry.tension_flags();
        Self {
            id,
            rule: Rule::from_formula(formula),
            formula,
            kind: entry.raw().get(4).copied().unwrap_or(0),
            scope: Scope::from_raw(reach),
            spread: entry.target_spread() == 1,
            restrictions: entry.ai_restrictions(),
            aim: TargetSide::from_raw(entry.target_side()),
            mp_cost: entry.signed_mp_cost(),
            enemy_power: (entry.solo_enemy_min_power(), entry.solo_enemy_max_power()),
            player_power: (entry.player_min_power(), entry.player_max_power()),
            wisdom: (entry.min_wisdom(), entry.max_wisdom()),
            variance: entry.variance(),
            element: entry.element(),
            category: entry.resist_category_primary(),
            enemy_category: entry.resist_category_secondary(),
            flags: entry.flags(),
            cap: entry.damage_cap(),
            uses_tension: tension & 1 != 0,
            level_bonus: tension & 2 != 0,
            weapon_flags: entry.weapon_flags(),
            pace: entry.raw().get(0x24).copied().unwrap_or(0),
        }
    }

    pub const fn has(&self, flag: u32) -> bool {
        self.flags & flag != 0
    }

    pub const fn weapon_has(&self, flag: u16) -> bool {
        self.weapon_flags & flag != 0
    }

    pub const fn fits_two_actions(&self) -> bool {
        self.pace & 1 != 0
    }

    pub const fn is_wise(&self) -> bool {
        self.wisdom.0 != 0 || self.wisdom.1 != 0
    }

    pub fn hunted_family(&self) -> Option<u8> {
        self.rule.and_then(Rule::hunted_family)
    }

    pub const fn is_reserved(&self) -> bool {
        self.restrictions & 1 != 0
    }

    pub const fn swings_weapon(&self) -> bool {
        self.formula == 0
    }

    pub fn is(&self, rule: Rule) -> bool {
        self.rule == Some(rule)
    }
}
