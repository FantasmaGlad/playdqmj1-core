use playdqmj1_formats::tables::ai::AiTables;
use playdqmj1_formats::tables::growth::{DamageItemTable, DamageTable};
use playdqmj1_formats::tables::item::ItemTable;
use playdqmj1_formats::tables::skill::{TokugiEntry, TokugiTable};

use crate::error::SimError;

pub const TOKUGI_NORMAL_ATTACK: u8 = 0;
pub const TOKUGI_DEFEND: u8 = 218;
pub const TOKUGI_PSYCHE_UP: u8 = 220;
pub const FLAG_FAST_PRIORITY: u32 = 1 << 4;
pub const FLAG_CRIT_ALLOWED: u32 = 1 << 5;
pub const FLAG_GUARD_HALVED: u32 = 1 << 6;
pub const FLAG_BARRIER_HALVED: u32 = 1 << 7;
pub const FLAG_ATK_STAGE: u32 = 1 << 10;
pub const TENSION_FLAG_SCALE: u16 = 1 << 0;
pub const TENSION_FLAG_LEVEL_BONUS: u16 = 1 << 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormulaKind {
    Physical,
    Defend,
    Spell,
    CurePoison,
    CureParalysisSleep,
    BuffAttack,
    PsycheUp,
    ItemHeal,
    ItemCure,
    Unsupported(u8),
}

impl FormulaKind {
    pub const fn from_index(idx: u8) -> Self {
        match idx {
            0 => Self::Physical,
            1 => Self::Defend,
            2..=15 => Self::Spell,
            39 => Self::CurePoison,
            40 => Self::CureParalysisSleep,
            41 => Self::BuffAttack,
            177 => Self::PsycheUp,
            191..=196 => Self::ItemHeal,
            197..=200 => Self::ItemCure,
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
    damage_items: Option<DamageItemTable<'a>>,
    items: Option<ItemTable<'a>>,
    ai: Option<AiTables<'a>>,
}

impl<'a> BattleRules<'a> {
    pub const fn new(damage: DamageTable<'a>, tokugi: TokugiTable<'a>) -> Self {
        Self {
            damage,
            tokugi,
            damage_items: None,
            items: None,
            ai: None,
        }
    }

    #[must_use]
    pub const fn with_items(
        mut self,
        damage_items: DamageItemTable<'a>,
        items: ItemTable<'a>,
    ) -> Self {
        self.damage_items = Some(damage_items);
        self.items = Some(items);
        self
    }

    #[must_use]
    pub const fn with_ai(mut self, ai: AiTables<'a>) -> Self {
        self.ai = Some(ai);
        self
    }

    pub const fn damage_items(&self) -> Option<DamageItemTable<'a>> {
        self.damage_items
    }

    pub const fn items(&self) -> Option<ItemTable<'a>> {
        self.items
    }

    pub const fn ai(&self) -> Option<AiTables<'a>> {
        self.ai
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
