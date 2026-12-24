use playdqmj1_formats::tables::ai::AiTables;
use playdqmj1_formats::tables::growth::{DamageItemTable, DamageTable};
use playdqmj1_formats::tables::item::ItemTable;
use playdqmj1_formats::tables::skill::TokugiTable;

use crate::aim::Aims;
use crate::error::SimError;
use crate::events::ActionKind;
use crate::family::item::ItemRule;
use crate::skill::{Scope, Skill};

pub(crate) const SKILL_ATTACK: u8 = 0;
pub(crate) const SKILL_MEMORIZE: u8 = 197;
pub(crate) const SKILL_DEFEND: u8 = 218;
pub(crate) const SKILL_PSYCHE_UP: u8 = 220;
pub(crate) const SKILL_STRIKE_FRIEND: u8 = 233;
pub(crate) const SKILL_STRIKE_FOE: u8 = 234;
pub(crate) const SKILL_IDLE: u8 = 235;
pub(crate) const SKILL_RELEASED_REVIVAL: u8 = 244;
pub(crate) const SKILL_RELEASED_HEALING: u8 = 245;
const SKILL_COUNT: usize = 256;
const IMPOSED_SKILLS: [u8; 8] = [
    SKILL_ATTACK,
    SKILL_DEFEND,
    SKILL_PSYCHE_UP,
    SKILL_STRIKE_FRIEND,
    SKILL_STRIKE_FOE,
    SKILL_IDLE,
    SKILL_RELEASED_REVIVAL,
    SKILL_RELEASED_HEALING,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Item {
    pub id: u8,
    pub rule: ItemRule,
    pub scope: Scope,
    pub min_effect: u8,
    pub max_effect: u8,
    pub use_up_chance: u8,
}

pub const RULES_VERSION: u16 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BattleRules<'a> {
    damage: DamageTable<'a>,
    tokugi: TokugiTable<'a>,
    aims: Aims<'a>,
    items: Option<(DamageItemTable<'a>, ItemTable<'a>)>,
}

impl<'a> BattleRules<'a> {
    pub fn new(
        damage: DamageTable<'a>,
        tokugi: TokugiTable<'a>,
        minds: &AiTables<'a>,
    ) -> Result<Self, SimError> {
        for (name, rows) in [("DamageTbl", damage.len()), ("TokugiDataTbl", tokugi.len())] {
            if rows < SKILL_COUNT {
                return Err(SimError::IncompleteCatalog { name, rows });
            }
        }
        let grouped = |class: &u8| usize::from(*class) < minds.pattern_group_count();
        if let Some(rows) = minds.action.iter().position(|class| !grouped(class)) {
            let name = "AI_ActionTBL";
            return Err(SimError::IncompleteCatalog { name, rows });
        }
        let rules = Self {
            damage,
            tokugi,
            aims: Aims::new(minds)?,
            items: None,
        };
        for tokugi_id in IMPOSED_SKILLS {
            rules.supported_skill(tokugi_id)?;
        }
        Ok(rules)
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

    pub(crate) const fn aims(&self) -> Aims<'a> {
        self.aims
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
            (_, Some(tokugi_id)) => kind.is_canonical() && self.supported_skill(tokugi_id).is_ok(),
            (_, None) => false,
        }
    }
}
