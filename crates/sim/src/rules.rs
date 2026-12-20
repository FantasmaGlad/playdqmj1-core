use playdqmj1_formats::tables::growth::DamageTable;
use playdqmj1_formats::tables::skill::{TokugiEntry, TokugiTable};

use crate::error::SimError;

pub const TOKUGI_NORMAL_ATTACK: u8 = 0;
pub const TOKUGI_DEFEND: u8 = 218;
pub const FLAG_CRIT_ALLOWED: u32 = 1 << 5;
pub const FLAG_GUARD_HALVED: u32 = 1 << 6;
pub const FLAG_BARRIER_HALVED: u32 = 1 << 7;
pub const TENSION_FLAG_SCALE: u16 = 1 << 0;
pub const TENSION_FLAG_LEVEL_BONUS: u16 = 1 << 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormulaKind {
    Physical,
    Defend,
    Spell,
    Unsupported(u8),
}

impl FormulaKind {
    pub const fn from_index(idx: u8) -> Self {
        match idx {
            0 => Self::Physical,
            1 => Self::Defend,
            2..=15 => Self::Spell,
            other => Self::Unsupported(other),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TokugiProfile {
    pub id: u8,
    pub formula: FormulaKind,
    pub mp_cost: u16,
    pub solo_enemy_min: i16,
    pub solo_enemy_max: i16,
    pub player_min: i16,
    pub player_max: i16,
    pub min_wisdom: i16,
    pub max_wisdom: i16,
    pub variance: i16,
    pub element: u8,
    pub resist_category_primary: u8,
    pub resist_category_secondary: u8,
    pub flags: u32,
    pub damage_cap: u16,
    pub tension_flags: u16,
}

impl TokugiProfile {
    pub fn from_entry(id: u8, formula_idx: u8, entry: TokugiEntry<'_>) -> Self {
        Self {
            id,
            formula: FormulaKind::from_index(formula_idx),
            mp_cost: entry.mp_cost(),
            solo_enemy_min: entry.solo_enemy_min_power(),
            solo_enemy_max: entry.solo_enemy_max_power(),
            player_min: entry.player_min_power(),
            player_max: entry.player_max_power(),
            min_wisdom: entry.min_wisdom(),
            max_wisdom: entry.max_wisdom(),
            variance: entry.variance(),
            element: entry.element(),
            resist_category_primary: entry.resist_category_primary(),
            resist_category_secondary: entry.resist_category_secondary(),
            flags: entry.flags(),
            damage_cap: entry.damage_cap(),
            tension_flags: entry.tension_flags(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BattleRules<'a> {
    damage: DamageTable<'a>,
    tokugi: TokugiTable<'a>,
}

impl<'a> BattleRules<'a> {
    pub const fn new(damage: DamageTable<'a>, tokugi: TokugiTable<'a>) -> Self {
        Self { damage, tokugi }
    }

    pub fn tokugi_profile(&self, tokugi_id: u8) -> Result<TokugiProfile, SimError> {
        let idx = usize::from(tokugi_id);
        let formula_idx = self
            .damage
            .formula_index(idx)
            .ok_or(SimError::InvalidTokugi { tokugi_id })?;
        let entry = self
            .tokugi
            .get(idx)
            .ok_or(SimError::InvalidTokugi { tokugi_id })?;
        Ok(TokugiProfile::from_entry(tokugi_id, formula_idx, entry))
    }
}
