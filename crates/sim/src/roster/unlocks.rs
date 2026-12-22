use playdqmj1_formats::tables::monster::{MonsterSpecies, STAT_LINE_LEN};
use playdqmj1_formats::tables::skill::{SKILL_TIER_COUNT, SkillSet, SkillTier};

use super::effect::TierEffect;
use super::fault::MemberFault;
use super::ids::IdSet;
use super::member::{SKILL_GROUP_COUNT, SkillGroup};
use super::rules::RosterRules;
use crate::spec::{MAX_KNOWN_SKILLS, SkillList, Traits};
use crate::state::RESISTANCE_COUNT;

const RAISED_TIER_LIMIT: u8 = 5;

#[derive(Debug, Clone, Copy)]
pub(super) struct Unlocks {
    pub resistances: [u8; RESISTANCE_COUNT],
    pub bonuses: [u16; STAT_LINE_LEN],
    traits: u32,
    learned: IdSet,
    replaced: IdSet,
}

pub(super) const fn settled(traits: u32) -> u32 {
    if traits & Traits::MP_MISER != 0 {
        traits & !Traits::MP_SAVER
    } else {
        traits
    }
}

fn reached_tiers(set: &SkillSet<'_>, points: u8) -> impl Iterator<Item = SkillTier> {
    let reached = |tier: &usize| {
        let cost = set.tier_cost(*tier);
        cost.is_some_and(|cost| cost <= u16::from(points))
    };
    let last = (0..SKILL_TIER_COUNT).rev().find(reached);
    set.tiers().take(last.map_or(0, |tier| tier + 1))
}

impl Unlocks {
    fn innate(species: &MonsterSpecies<'_>) -> Self {
        let tiers = species.resistances();
        let traits = species.innate_traits().iter();
        Self {
            resistances: core::array::from_fn(|element| tiers[element]),
            bonuses: [0; STAT_LINE_LEN],
            traits: traits.fold(0, |known, &number| known | Traits::bit(number)),
            learned: IdSet::default(),
            replaced: IdSet::default(),
        }
    }

    fn learn(&mut self, tier: &SkillTier) -> Option<()> {
        if tier.tokugi != 0 {
            self.learned.insert(u8::try_from(tier.tokugi).ok()?);
            for id in tier.replaced {
                self.replaced.insert(u8::try_from(id).ok()?);
            }
        }
        Some(())
    }

    pub fn traits(&self) -> u32 {
        settled(self.traits)
    }

    pub fn skills(&self) -> Option<SkillList> {
        let mut ids = [0; MAX_KNOWN_SKILLS];
        let mut len = 0;
        for id in self
            .learned
            .iter()
            .filter(|&id| !self.replaced.contains(id))
        {
            *ids.get_mut(len)? = id;
            len += 1;
        }
        SkillList::new(&ids[..len]).ok()
    }
}

impl RosterRules<'_> {
    pub(super) fn unlocks(
        &self,
        species: &MonsterSpecies<'_>,
        groups: [SkillGroup; SKILL_GROUP_COUNT],
    ) -> Result<Unlocks, MemberFault> {
        let mut unlocks = Unlocks::innate(species);
        for chosen in groups.iter().filter(|chosen| chosen.group != 0) {
            let set = self.skill_set(chosen.group).ok_or(MemberFault::Groups)?;
            for tier in reached_tiers(&set, chosen.points) {
                unlocks.learn(&tier).ok_or(MemberFault::Groups)?;
                self.apply(&mut unlocks, tier.effect)
                    .ok_or(MemberFault::Groups)?;
            }
        }
        Ok(unlocks)
    }

    fn apply(&self, unlocks: &mut Unlocks, code: u8) -> Option<()> {
        match TierEffect::from_code(code)? {
            TierEffect::None => {}
            TierEffect::Trait(bit) => unlocks.traits |= bit,
            TierEffect::Bonus { stat, step } => {
                unlocks.bonuses[stat] += u16::from(self.tables.bonuses.amount(stat, step)?);
            }
            TierEffect::Resistance { element } => {
                if unlocks.resistances[element] < RAISED_TIER_LIMIT {
                    unlocks.resistances[element] += 1;
                }
            }
        }
        Some(())
    }
}
