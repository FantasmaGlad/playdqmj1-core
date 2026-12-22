use playdqmj1_formats::tables::monster::MonsterSpecies;

use super::fault::{MemberFault, TeamRefusal};
use super::member::{FighterStats, MonsterOrigin, TeamMember};
use super::recruit::is_playable;
use super::rules::RosterRules;
use super::unlocks::settled;
use crate::fighter::MAX_ATTRIBUTE;
use crate::spec::{FighterSpec, Inventory, Traits};
use crate::state::MAX_TEAM_SIZE;
use crate::teams::{MAX_LEVEL, MAX_VITALITY};

const MAX_SYNTHESIS: u8 = 99;

const fn level_limit(synthesis: u8) -> u8 {
    match synthesis {
        0..=4 => 50,
        5..=9 => 75,
        _ => MAX_LEVEL,
    }
}

fn check(condition: bool, fault: MemberFault) -> Result<(), MemberFault> {
    if condition { Ok(()) } else { Err(fault) }
}

fn can_fight(stats: &FighterStats) -> bool {
    let attributes = [stats.attack, stats.defense, stats.agility, stats.wisdom];
    (1..=MAX_VITALITY).contains(&stats.max_hp)
        && stats.max_mp <= MAX_VITALITY
        && attributes.iter().all(|&value| value <= MAX_ATTRIBUTE)
}

impl RosterRules<'_> {
    pub fn traits(&self, origin: &MonsterOrigin) -> Result<Traits, MemberFault> {
        let species = self
            .species(origin.species_id)
            .ok_or(MemberFault::Species)?;
        let unlocks = self.unlocks(&species, origin.skill_groups)?;
        Traits::from_bits(unlocks.traits()).ok_or(MemberFault::Traits)
    }

    pub fn fighter(&self, member: &TeamMember) -> Result<FighterSpec, MemberFault> {
        let TeamMember { origin, stats, .. } = member;
        let species = self
            .species(origin.species_id)
            .ok_or(MemberFault::Species)?;
        check((1..=MAX_LEVEL).contains(&origin.level), MemberFault::Level)?;
        check(can_fight(stats), MemberFault::Stats)?;
        let unlocks = self.unlocks(&species, origin.skill_groups)?;
        Ok(FighterSpec {
            species_id: origin.species_id,
            family: species.family(),
            level: origin.level,
            max_hp: stats.max_hp,
            max_mp: stats.max_mp,
            attack: stats.attack,
            defense: stats.defense,
            agility: stats.agility,
            wisdom: stats.wisdom,
            resistances: unlocks.resistances,
            traits: member.traits,
            weapon: member.weapon,
            skills: unlocks.skills().ok_or(MemberFault::Groups)?,
        })
    }

    pub fn judge(&self, members: &[TeamMember], items: &Inventory) -> Result<(), TeamRefusal> {
        let count = members.len();
        if !(1..=MAX_TEAM_SIZE).contains(&count) {
            return Err(TeamRefusal::Size { count });
        }
        if !items.as_slice().is_empty() {
            return Err(TeamRefusal::Items);
        }
        for (index, member) in (0u8..).zip(members) {
            self.judge_member(member)
                .map_err(|fault| TeamRefusal::Member { index, fault })?;
        }
        Ok(())
    }

    fn judge_member(&self, member: &TeamMember) -> Result<(), MemberFault> {
        let origin = &member.origin;
        let species = self.species(origin.species_id).filter(is_playable);
        let species = species.ok_or(MemberFault::Species)?;
        check(origin.synthesis <= MAX_SYNTHESIS, MemberFault::Synthesis)?;
        let levels = 1..=level_limit(origin.synthesis);
        check(levels.contains(&origin.level), MemberFault::Level)?;
        self.check_groups(&species, origin)?;
        self.check_points(origin)?;
        self.check_recruit(&species, origin)?;
        self.check_traits(member)?;
        self.check_weapon(&species, member)?;
        self.check_stats(member)
    }

    fn max_points(&self, group: u8) -> u16 {
        let set = self.skill_set(group).filter(|_| group != 0);
        set.map_or(0, |set| set.max_points())
    }

    fn check_groups(
        &self,
        species: &MonsterSpecies<'_>,
        origin: &MonsterOrigin,
    ) -> Result<(), MemberFault> {
        let groups = origin.skill_groups.map(|chosen| chosen.group);
        let used = groups.iter().take_while(|&&group| group != 0).count();
        let (chosen, empty) = groups.split_at(used);
        let distinct = (1..used).all(|at| !chosen[..at].contains(&chosen[at]));
        let sound = distinct
            && empty.iter().all(|&group| group == 0)
            && chosen.iter().all(|&group| self.max_points(group) > 0)
            && (used > 0 || self.comes_without_groups(species, origin));
        check(sound, MemberFault::Groups)
    }

    fn check_points(&self, origin: &MonsterOrigin) -> Result<(), MemberFault> {
        let mut chosen = origin.skill_groups.iter();
        let bounded = chosen.all(|slot| u16::from(slot.points) <= self.max_points(slot.group));
        check(bounded, MemberFault::Points)
    }

    fn check_traits(&self, member: &TeamMember) -> Result<(), MemberFault> {
        let expected = self.traits(&member.origin)?.bits();
        let declared = member.traits.bits();
        let left_over = member.origin.synthesis > 0
            && declared & !expected & !self.granted_traits == 0
            && declared == settled(declared | expected);
        check(declared == expected || left_over, MemberFault::Traits)
    }

    fn check_weapon(
        &self,
        species: &MonsterSpecies<'_>,
        member: &TeamMember,
    ) -> Result<(), MemberFault> {
        if member.weapon == 0 {
            return Ok(());
        }
        let weapon = self.weapon(member.weapon).ok_or(MemberFault::Weapon)?;
        let kind = 1u8.checked_shl(u32::from(weapon.weapon_type()));
        let suits = kind.is_some_and(|kind| species.weapon_types() & kind != 0);
        let masters = member.traits.has(Traits::WEAPON_MASTER);
        check(suits || masters, MemberFault::Weapon)
    }

    fn check_stats(&self, member: &TeamMember) -> Result<(), MemberFault> {
        let range = self.stat_range(&member.origin, member.weapon)?;
        let [lowest, highest] = range.map(FighterStats::to_array);
        let stats = member.stats.to_array();
        let within = (0..stats.len()).all(|at| (lowest[at]..=highest[at]).contains(&stats[at]));
        check(within, MemberFault::Stats)
    }
}
