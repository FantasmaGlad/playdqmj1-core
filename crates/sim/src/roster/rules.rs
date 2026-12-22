use playdqmj1_formats::tables::growth::{ABILITY_CURVES_COUNT, AbilityCurveTable};
use playdqmj1_formats::tables::item::{ItemEntry, ItemTable};
use playdqmj1_formats::tables::monster::{BattleEnemyTable, MonsterSpecies, MonsterSpeciesTable};
use playdqmj1_formats::tables::skill::{SkillBonusTable, SkillSet, SkillSetTable};

use super::effect::TierEffect;
use super::fault::RosterError;
use super::ids::IdSet;
use crate::spec::Traits;
use crate::state::RESISTANCE_COUNT;

const MAX_RESISTANCE_TIER: u8 = 7;
const TEACHES_SKILL_GROUP: u8 = 0x1A;
const FIRST_WEAPON_CATEGORY: u8 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RosterTables<'a> {
    pub species: MonsterSpeciesTable<'a>,
    pub enemies: BattleEnemyTable<'a>,
    pub growth: AbilityCurveTable<'a>,
    pub skill_sets: SkillSetTable<'a>,
    pub bonuses: SkillBonusTable<'a>,
    pub items: ItemTable<'a>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RosterRules<'a> {
    pub(super) tables: RosterTables<'a>,
    pub(super) taught_groups: IdSet,
    pub(super) granted_traits: u32,
}

fn is_consistent(species: &MonsterSpecies<'_>) -> bool {
    let mut curves = species.growth_curves().as_flattened().iter();
    let tiers = species.resistances();
    curves.all(|&curve| usize::from(curve) < ABILITY_CURVES_COUNT)
        && tiers[..RESISTANCE_COUNT]
            .iter()
            .all(|&tier| tier <= MAX_RESISTANCE_TIER)
        && species
            .innate_traits()
            .iter()
            .all(|&number| number <= Traits::COUNT)
}

fn granted_traits(set: &SkillSet<'_>) -> Option<u32> {
    set.tiers().try_fold(0, |granted, tier| {
        let mut ids = tier.replaced.into_iter().chain([tier.tokugi]);
        let known = ids.all(|id| u8::try_from(id).is_ok());
        match TierEffect::from_code(tier.effect).filter(|_| known)? {
            TierEffect::Trait(bit) => Some(granted | bit),
            _ => Some(granted),
        }
    })
}

impl<'a> RosterRules<'a> {
    pub fn new(tables: RosterTables<'a>) -> Result<Self, RosterError> {
        let mut species = tables.species.iter();
        if let Some(row) = species.position(|species| !is_consistent(&species)) {
            return Err(RosterError {
                table: "EnmyKindTbl",
                row,
            });
        }
        let mut rules = Self {
            tables,
            taught_groups: IdSet::default(),
            granted_traits: 0,
        };
        for (row, set) in tables.skill_sets.iter().enumerate() {
            rules.granted_traits |= granted_traits(&set).ok_or(RosterError {
                table: "SkillTbl",
                row,
            })?;
        }
        for item in tables.items.iter() {
            if item.field_effect() == TEACHES_SKILL_GROUP {
                rules.taught_groups.insert(item.taught_skill_group());
            }
        }
        Ok(rules)
    }

    pub(super) fn species(&self, species_id: u16) -> Option<MonsterSpecies<'a>> {
        let row = usize::from(species_id);
        self.tables.species.get(row).filter(|_| row != 0)
    }

    pub(super) fn skill_set(&self, group: u8) -> Option<SkillSet<'a>> {
        self.tables.skill_sets.get(usize::from(group))
    }

    pub(super) fn weapon(&self, item_id: u8) -> Option<ItemEntry<'a>> {
        let item = self.tables.items.get(usize::from(item_id));
        item.filter(|item| item.category() >= FIRST_WEAPON_CATEGORY)
    }
}
