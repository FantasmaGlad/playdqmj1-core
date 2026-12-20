use crate::error::{FormatError, read_u16_le};
use crate::tables::MagicTable;

pub const SKILL_MAGIC: [u8; 4] = *b"SKIL";
pub const TOKUGI_RECORD_SIZE: usize = 40;
pub const SKILL_POINT_LEVELS: usize = 99;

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
        if tier >= 10 {
            return None;
        }
        read_u16_le(self.raw, 6 + tier * 4).ok()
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

    pub fn min_power(&self) -> u16 {
        read_u16_le(self.raw, 8).unwrap_or(0)
    }

    pub fn max_power(&self) -> u16 {
        read_u16_le(self.raw, 10).unwrap_or(0)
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
