use playdqmj1_formats::tables::growth::{DamageItemTable, DamageTable};
use playdqmj1_formats::tables::item::ItemTable;
use playdqmj1_formats::tables::skill::TokugiTable;

use crate::error::SimError;
use crate::events::ActionKind;
use crate::family::item::ItemRule;
use crate::skill::{Scope, Skill};

pub(crate) const SKILL_ATTACK: u8 = 0;
pub(crate) const SKILL_DEFEND: u8 = 218;
pub(crate) const SKILL_PSYCHE_UP: u8 = 220;
const SKILL_COUNT: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Item {
    pub id: u8,
    pub rule: ItemRule,
    pub scope: Scope,
    pub min_effect: u8,
    pub max_effect: u8,
    pub use_up_chance: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BattleRules<'a> {
    damage: DamageTable<'a>,
    tokugi: TokugiTable<'a>,
    items: Option<(DamageItemTable<'a>, ItemTable<'a>)>,
}

impl<'a> BattleRules<'a> {
    pub const fn new(damage: DamageTable<'a>, tokugi: TokugiTable<'a>) -> Self {
        Self {
            damage,
            tokugi,
            items: None,
        }
    }

    #[must_use]
    pub const fn with_items(
        mut self,
        damage_items: DamageItemTable<'a>,
        items: ItemTable<'a>,
    ) -> Self {
        self.items = Some((damage_items, items));
        self
    }

    pub(crate) fn require_complete(&self) -> Result<(), SimError> {
        for (name, rows) in [
            ("DamageTbl", self.damage.len()),
            ("TokugiDataTbl", self.tokugi.len()),
        ] {
            if rows < SKILL_COUNT {
                return Err(SimError::IncompleteCatalog { name, rows });
            }
        }
        Ok(())
    }

    pub(crate) fn skill(&self, tokugi_id: u8) -> Result<Skill, SimError> {
        let index = usize::from(tokugi_id);
        let missing = SimError::InvalidTokugi { tokugi_id };
        let formula = self.damage.formula_index(index).ok_or(missing)?;
        let reach = self.damage.reach(index).ok_or(missing)?;
        let entry = self.tokugi.get(index).ok_or(missing)?;
        Ok(Skill::new(tokugi_id, formula, reach, entry))
    }

    pub(crate) fn supported_skill(&self, tokugi_id: u8) -> Result<Skill, SimError> {
        let skill = self.skill(tokugi_id)?;
        if skill.rule.is_some() {
            return Ok(skill);
        }
        Err(SimError::UnsupportedFormula {
            tokugi_id,
            formula: self
                .damage
                .formula_index(usize::from(tokugi_id))
                .ok_or(SimError::InvalidTokugi { tokugi_id })?,
        })
    }

    pub(crate) fn item(&self, item_id: u8) -> Result<Item, SimError> {
        let (damage_items, items) = self
            .items
            .ok_or(SimError::MissingCatalog { name: "ItemTbl" })?;
        let index = usize::from(item_id);
        let missing = SimError::InvalidItem { item_id };
        let entry = items.get(index).ok_or(missing)?;
        let formula = damage_items.formula_index(index).ok_or(missing)?;
        let reach = damage_items.effect_flags(index).ok_or(missing)?;
        Ok(Item {
            id: item_id,
            rule: ItemRule::from_formula(formula)
                .ok_or(SimError::UnsupportedItem { item_id, formula })?,
            scope: Scope::from_raw(reach),
            min_effect: entry.min_effect(),
            max_effect: entry.max_effect(),
            use_up_chance: entry.use_up_chance(),
        })
    }

    pub fn supports(&self, kind: ActionKind) -> bool {
        match (kind, kind.skill_id()) {
            (ActionKind::Item(item_id), _) => self.item(item_id).is_ok(),
            (_, Some(tokugi_id)) => self.supported_skill(tokugi_id).is_ok(),
            (_, None) => false,
        }
    }
}
