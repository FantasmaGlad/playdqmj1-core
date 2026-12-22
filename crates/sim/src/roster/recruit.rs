use playdqmj1_formats::tables::monster::{BattleEnemy, MonsterSpecies};

use super::fault::MemberFault;
use super::member::MonsterOrigin;
use super::rules::RosterRules;

pub(super) const CHANGING_FAMILY: u8 = 8;

pub(super) fn is_playable(species: &MonsterSpecies<'_>) -> bool {
    species.library_number() != 0
}

impl<'a> RosterRules<'a> {
    pub(super) fn recruits(
        &self,
        species_id: u16,
        species: &MonsterSpecies<'_>,
    ) -> impl Iterator<Item = BattleEnemy<'a>> {
        let changes_species = species.family() == CHANGING_FAMILY;
        self.tables.enemies.iter().filter(move |enemy| {
            enemy.species_id() == species_id
                || (changes_species && self.changes_species(enemy.species_id()))
        })
    }

    fn changes_species(&self, species_id: u16) -> bool {
        self.species(species_id)
            .is_some_and(|species| is_playable(&species) && species.family() == CHANGING_FAMILY)
    }

    pub(super) fn check_recruit(
        &self,
        species: &MonsterSpecies<'_>,
        origin: &MonsterOrigin,
    ) -> Result<(), MemberFault> {
        if origin.synthesis > 0 {
            return Ok(());
        }
        let recruits = || self.recruits(origin.species_id, species);
        let all_from = |lot: &[u8]| {
            let mut chosen = origin.skill_groups.iter().map(|chosen| chosen.group);
            chosen.all(|group| {
                group == 0 || lot.contains(&group) || self.taught_groups.contains(group)
            })
        };
        let reached = recruits().any(|recruit| recruit.level() <= origin.level);
        let taught = all_from(&[species.skill_group()])
            || recruits().any(|recruit| all_from(&recruit.skill_groups()));
        if reached && taught {
            Ok(())
        } else {
            Err(MemberFault::Origin)
        }
    }

    pub(super) fn comes_without_groups(
        &self,
        species: &MonsterSpecies<'_>,
        origin: &MonsterOrigin,
    ) -> bool {
        let mut recruits = self.recruits(origin.species_id, species);
        origin.synthesis == 0
            && recruits
                .any(|recruit| recruit.level() <= origin.level && recruit.skill_groups() == [0; 3])
    }
}
