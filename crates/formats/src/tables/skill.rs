use crate::error::{FormatError, read_u16_le, read_u32_le};
use crate::tables::MagicTable;
use crate::tables::monster::STAT_LINE_LEN;

pub const SKILL_MAGIC: [u8; 4] = *b"SKIL";
pub const TOKUGI_RECORD_SIZE: usize = 40;
pub const SKILL_POINT_LEVELS: usize = 99;
pub const SKILL_TIER_COUNT: usize = 10;
pub const SKILL_BONUS_STEPS: usize = 10;
pub const SKILL_BONUS_LEN: usize = 2 * SKILL_BONUS_ROW_LEN;

const SKILL_BONUS_ROW_LEN: usize = 12;
const VITAL_STATS: usize = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SkillTier {
    pub cost: u16,
    pub tokugi: u16,
    pub replaced: [u16; 3],
    pub effect: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SkillSet<'a> {
    raw: &'a [u8],
}

impl<'a> SkillSet<'a> {
    pub fn raw(&self) -> &'a [u8] {
        self.raw
    }

    pub fn max_points(&self) -> u16 {
        read_u16_le(self.raw, 2).unwrap_or(0)
    }

    pub fn tier_cost(&self, tier: usize) -> Option<u16> {
        if tier >= SKILL_TIER_COUNT {
            return None;
        }
        read_u16_le(self.raw, 6 + tier * 4).ok()
    }

    pub fn tier(&self, tier: usize) -> Option<SkillTier> {
        let cost = self.tier_cost(tier)?;
        let learned = 0x2C + tier * 12;
        let half = |offset| read_u16_le(self.raw, offset).unwrap_or(0);
        Some(SkillTier {
            cost,
            tokugi: half(learned),
            replaced: [2, 4, 6].map(|offset| half(learned + offset)),
            effect: self.raw[0xA4 + tier * 4],
        })
    }

    pub fn tiers(&self) -> impl Iterator<Item = SkillTier> {
        (0..SKILL_TIER_COUNT).filter_map(|tier| self.tier(tier))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SkillSetTable<'a>(MagicTable<'a, 240>);

impl<'a> SkillSetTable<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self, FormatError> {
        MagicTable::parse(data, SKILL_MAGIC, "SkillTbl").map(Self)
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn get(&self, index: usize) -> Option<SkillSet<'a>> {
        self.0.record(index).map(|raw| SkillSet { raw })
    }

    pub fn iter(&self) -> impl Iterator<Item = SkillSet<'a>> + use<'a> {
        self.0.iter().map(|raw| SkillSet { raw })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SkillBonusTable<'a> {
    data: &'a [u8; SKILL_BONUS_LEN],
}

impl<'a> SkillBonusTable<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self, FormatError> {
        let data = data.try_into().map_err(|_| FormatError::InvalidLength {
            table: "skill bonus table",
            expected: SKILL_BONUS_LEN,
            actual: data.len(),
        })?;
        Ok(Self { data })
    }

    pub fn amount(&self, stat: usize, step: usize) -> Option<u8> {
        if stat >= STAT_LINE_LEN || step >= SKILL_BONUS_STEPS {
            return None;
        }
        let row = usize::from(stat >= VITAL_STATS);
        self.data.get(row * SKILL_BONUS_ROW_LEN + step).copied()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TokugiEntry<'a> {
    raw: &'a [u8],
}

impl<'a> TokugiEntry<'a> {
    pub fn raw(&self) -> &'a [u8] {
        self.raw
    }

    pub fn category(&self) -> u8 {
        self.raw[0]
    }

    pub fn mp_cost(&self) -> u16 {
        read_u16_le(self.raw, 2).unwrap_or(0)
    }

    pub fn signed_mp_cost(&self) -> i16 {
        i16::from_le_bytes([self.raw[2], self.raw[3]])
    }

    pub fn target_side(&self) -> u8 {
        self.raw[5]
    }

    pub fn target_spread(&self) -> u8 {
        self.raw[6]
    }

    pub fn ai_restrictions(&self) -> u8 {
        self.raw[25]
    }

    pub fn solo_enemy_min_power(&self) -> i16 {
        i16::from_le_bytes([self.raw[8], self.raw[9]])
    }

    pub fn solo_enemy_max_power(&self) -> i16 {
        i16::from_le_bytes([self.raw[10], self.raw[11]])
    }

    pub fn player_min_power(&self) -> i16 {
        i16::from_le_bytes([self.raw[12], self.raw[13]])
    }

    pub fn player_max_power(&self) -> i16 {
        i16::from_le_bytes([self.raw[14], self.raw[15]])
    }

    pub fn min_wisdom(&self) -> i16 {
        i16::from_le_bytes([self.raw[16], self.raw[17]])
    }

    pub fn max_wisdom(&self) -> i16 {
        i16::from_le_bytes([self.raw[18], self.raw[19]])
    }

    pub fn variance(&self) -> i16 {
        i16::from_le_bytes([self.raw[20], self.raw[21]])
    }

    pub fn element(&self) -> u8 {
        self.raw[22]
    }

    pub fn resist_category_primary(&self) -> u8 {
        self.raw[23]
    }

    pub fn resist_category_secondary(&self) -> u8 {
        self.raw[24]
    }

    pub fn flags(&self) -> u32 {
        read_u32_le(self.raw, 28).unwrap_or(0)
    }

    pub fn damage_cap(&self) -> u16 {
        read_u16_le(self.raw, 32).unwrap_or(0xFFFF)
    }

    pub fn tension_flags(&self) -> u16 {
        read_u16_le(self.raw, 34).unwrap_or(0)
    }

    pub fn weapon_flags(&self) -> u16 {
        read_u16_le(self.raw, 38).unwrap_or(0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TokugiTable<'a> {
    data: &'a [u8],
}

impl<'a> TokugiTable<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self, FormatError> {
        if data.is_empty() || !data.len().is_multiple_of(TOKUGI_RECORD_SIZE) {
            return Err(FormatError::InvalidAlignment {
                table: "TokugiDataTbl",
                size: data.len(),
                stride: TOKUGI_RECORD_SIZE,
            });
        }
        Ok(Self { data })
    }

    pub fn len(&self) -> usize {
        self.data.len() / TOKUGI_RECORD_SIZE
    }

    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    pub fn get(&self, index: usize) -> Option<TokugiEntry<'a>> {
        let start = index.checked_mul(TOKUGI_RECORD_SIZE)?;
        let end = start.checked_add(TOKUGI_RECORD_SIZE)?;
        self.data.get(start..end).map(|raw| TokugiEntry { raw })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SkillPointTable<'a> {
    points: &'a [u8; SKILL_POINT_LEVELS],
}

impl<'a> SkillPointTable<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self, FormatError> {
        let points: &'a [u8; SKILL_POINT_LEVELS] =
            data.try_into().map_err(|_| FormatError::InvalidLength {
                table: "SkillPointTbl",
                expected: SKILL_POINT_LEVELS,
                actual: data.len(),
            })?;
        Ok(Self { points })
    }

    pub fn points_at_level(&self, level: usize) -> Option<u8> {
        if level == 0 || level > SKILL_POINT_LEVELS {
            return None;
        }
        Some(self.points[level - 1])
    }

    pub fn as_slice(&self) -> &'a [u8] {
        self.points
    }
}
