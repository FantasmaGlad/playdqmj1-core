use playdqmj1_formats::tables::growth::LEVELS_COUNT;
use playdqmj1_formats::tables::monster::{BattleEnemy, MonsterSpecies, STAT_LINE_LEN};

use super::fault::MemberFault;
use super::member::{FighterStats, MonsterOrigin};
use super::recruit::CHANGING_FAMILY;
use super::rules::RosterRules;
use crate::fighter::MAX_ATTRIBUTE;
use crate::teams::MAX_LEVEL;

type StatLine = [u16; STAT_LINE_LEN];

const NEWBORN: StatLine = [1, 0, 0, 0, 0, 0];
const BAND_STARTS: [usize; 3] = [10, 40, 50];
const RECRUIT_RATES: core::ops::Range<u32> = 90..110;

struct Growth([StatLine; LEVELS_COUNT + 1]);

impl Growth {
    fn raise(&self, base: StatLine, from: u8, to: u8, ceiling: StatLine) -> StatLine {
        let (start, end) = (self.0[usize::from(from)], self.0[usize::from(to)]);
        core::array::from_fn(|stat| {
            let raised = base[stat] + end[stat] - start[stat];
            raised.min(ceiling[stat]).max(NEWBORN[stat])
        })
    }
}

fn recruited(stat: u16, offset: i16, rate: u32) -> u16 {
    let scaled = u32::from(stat.wrapping_add_signed(offset)) * rate / 100;
    let [low, high, ..] = scaled.to_le_bytes();
    u16::from_le_bytes([low, high])
}

fn weakest_recruit(recruit: &BattleEnemy<'_>, ceiling: StatLine) -> StatLine {
    let (stats, offsets) = (recruit.stats(), recruit.stat_offsets());
    core::array::from_fn(|index| {
        let (stat, offset) = (stats[index], offsets[index]);
        let rolls = RECRUIT_RATES.flat_map(|rate| {
            [stat, stat.min(MAX_ATTRIBUTE)].map(|stat| recruited(stat, offset, rate))
        });
        rolls.fold(stat, u16::min).min(ceiling[index])
    })
}

fn ceiling(species: &MonsterSpecies<'_>) -> StatLine {
    species
        .max_stats()
        .to_array()
        .map(|stat| stat.min(MAX_ATTRIBUTE))
}

impl RosterRules<'_> {
    fn growth(&self, species: &MonsterSpecies<'_>) -> Option<Growth> {
        let mut gained = [[0; STAT_LINE_LEN]; LEVELS_COUNT + 1];
        for left in 1..LEVELS_COUNT {
            let band = BAND_STARTS.iter().filter(|&&start| left >= start).count();
            for (stat, curves) in species.growth_curves().iter().enumerate() {
                let step = self.tables.growth.delta(usize::from(curves[band]), left)?;
                gained[left + 1][stat] = gained[left][stat] + u16::from(step);
            }
        }
        Some(Growth(gained))
    }

    fn lowest_base(
        &self,
        species: &MonsterSpecies<'_>,
        origin: &MonsterOrigin,
    ) -> Result<StatLine, MemberFault> {
        if species.family() == CHANGING_FAMILY {
            return Ok(NEWBORN);
        }
        let (level, ceiling) = (origin.level, ceiling(species));
        let growth = self.growth(species).ok_or(MemberFault::Species)?;
        if origin.synthesis > 0 {
            return Ok(growth.raise(NEWBORN, 1, level, ceiling));
        }
        self.recruits(origin.species_id, species)
            .filter(|recruit| recruit.level() <= level)
            .map(|recruit| {
                let start = weakest_recruit(&recruit, ceiling);
                growth.raise(start, recruit.level(), level, ceiling)
            })
            .reduce(|low, other| core::array::from_fn(|stat| low[stat].min(other[stat])))
            .ok_or(MemberFault::Origin)
    }

    pub fn stat_range(
        &self,
        origin: &MonsterOrigin,
        weapon: u8,
    ) -> Result<[FighterStats; 2], MemberFault> {
        if !(1..=MAX_LEVEL).contains(&origin.level) {
            return Err(MemberFault::Level);
        }
        let species = self
            .species(origin.species_id)
            .ok_or(MemberFault::Species)?;
        let mut bonuses = self.unlocks(&species, origin.skill_groups)?.bonuses;
        if weapon != 0 {
            let carried = self.weapon(weapon).ok_or(MemberFault::Weapon)?;
            for (total, bonus) in bonuses.iter_mut().zip(carried.weapon_bonuses()) {
                *total += u16::from(bonus);
            }
        }
        let lowest = self.lowest_base(&species, origin)?;
        Ok([lowest, ceiling(&species)].map(|base| {
            FighterStats::from_array(core::array::from_fn(|stat| {
                (base[stat] + bonuses[stat]).min(MAX_ATTRIBUTE)
            }))
        }))
    }
}
