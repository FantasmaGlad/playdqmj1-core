use playdqmj1_formats::tables::monster::STAT_LINE_LEN;

use crate::spec::Traits;

pub const SKILL_GROUP_COUNT: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SkillGroup {
    pub group: u8,
    pub points: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MonsterOrigin {
    pub species_id: u16,
    pub level: u8,
    pub synthesis: u8,
    pub skill_groups: [SkillGroup; SKILL_GROUP_COUNT],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FighterStats {
    pub max_hp: u16,
    pub max_mp: u16,
    pub attack: u16,
    pub defense: u16,
    pub agility: u16,
    pub wisdom: u16,
}

impl FighterStats {
    pub const fn from_array(line: [u16; STAT_LINE_LEN]) -> Self {
        Self {
            max_hp: line[0],
            max_mp: line[1],
            attack: line[2],
            defense: line[3],
            agility: line[4],
            wisdom: line[5],
        }
    }

    pub const fn to_array(self) -> [u16; STAT_LINE_LEN] {
        [
            self.max_hp,
            self.max_mp,
            self.attack,
            self.defense,
            self.agility,
            self.wisdom,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TeamMember {
    pub origin: MonsterOrigin,
    pub weapon: u8,
    pub traits: Traits,
    pub stats: FighterStats,
}
