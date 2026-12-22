use crate::error::{FormatError, read_u16_le, read_u32_le};

pub const LEVELS_COUNT: usize = 99;
pub const ABILITY_CURVES_COUNT: usize = 32;
pub const ABILITY_TABLE_LEN: usize = ABILITY_CURVES_COUNT * LEVELS_COUNT;
pub const EXP_CURVES_COUNT: usize = 18;
pub const EXP_TABLE_LEN: usize = EXP_CURVES_COUNT * LEVELS_COUNT * 4;
pub const DAMAGE_RECORD_SIZE: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AbilityCurveTable<'a> {
    data: &'a [u8],
}

impl<'a> AbilityCurveTable<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self, FormatError> {
        if data.len() != ABILITY_TABLE_LEN {
            return Err(FormatError::InvalidLength {
                table: "AbilityTbl",
                expected: ABILITY_TABLE_LEN,
                actual: data.len(),
            });
        }
        Ok(Self { data })
    }

    pub fn delta(&self, curve: usize, level: usize) -> Option<u8> {
        if curve >= ABILITY_CURVES_COUNT || level == 0 || level >= LEVELS_COUNT {
            return None;
        }
        self.data.get(curve * LEVELS_COUNT + level).copied()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExperienceTable<'a> {
    data: &'a [u8],
}

impl<'a> ExperienceTable<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self, FormatError> {
        if data.len() != EXP_TABLE_LEN {
            return Err(FormatError::InvalidLength {
                table: "ExperienceTbl",
                expected: EXP_TABLE_LEN,
                actual: data.len(),
            });
        }
        Ok(Self { data })
    }

    pub fn exp_for_level(&self, curve: usize, level: usize) -> Option<u32> {
        if curve >= EXP_CURVES_COUNT || level == 0 || level > LEVELS_COUNT {
            return None;
        }
        let offset = (curve * LEVELS_COUNT + (level - 1)) * 4;
        read_u32_le(self.data, offset).ok()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DamageTable<'a> {
    data: &'a [u8],
}

impl<'a> DamageTable<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self, FormatError> {
        if data.is_empty() || !data.len().is_multiple_of(DAMAGE_RECORD_SIZE) {
            return Err(FormatError::InvalidAlignment {
                table: "DamageTbl",
                size: data.len(),
                stride: DAMAGE_RECORD_SIZE,
            });
        }
        Ok(Self { data })
    }

    pub fn len(&self) -> usize {
        self.data.len() / DAMAGE_RECORD_SIZE
    }

    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    pub fn entry(&self, index: usize) -> Option<[u16; 4]> {
        let base = index.checked_mul(DAMAGE_RECORD_SIZE)?;
        Some([
            read_u16_le(self.data, base).ok()?,
            read_u16_le(self.data, base.checked_add(2)?).ok()?,
            read_u16_le(self.data, base.checked_add(4)?).ok()?,
            read_u16_le(self.data, base.checked_add(6)?).ok()?,
        ])
    }

    pub fn formula_index(&self, index: usize) -> Option<u8> {
        let base = index.checked_mul(DAMAGE_RECORD_SIZE)?;
        self.data.get(base).copied()
    }

    pub fn reach(&self, index: usize) -> Option<u8> {
        let base = index.checked_mul(DAMAGE_RECORD_SIZE)?;
        self.data.get(base.checked_add(4)?).copied()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DamageItemTable<'a> {
    data: &'a [u8],
}

impl<'a> DamageItemTable<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self, FormatError> {
        if data.is_empty() || !data.len().is_multiple_of(DAMAGE_RECORD_SIZE) {
            return Err(FormatError::InvalidAlignment {
                table: "DamageItemTbl",
                size: data.len(),
                stride: DAMAGE_RECORD_SIZE,
            });
        }
        Ok(Self { data })
    }

    pub fn len(&self) -> usize {
        self.data.len() / DAMAGE_RECORD_SIZE
    }

    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    pub fn record(&self, index: usize) -> Option<&'a [u8]> {
        let base = index.checked_mul(DAMAGE_RECORD_SIZE)?;
        let end = base.checked_add(DAMAGE_RECORD_SIZE)?;
        self.data.get(base..end)
    }

    pub fn formula_index(&self, index: usize) -> Option<u8> {
        let base = index.checked_mul(DAMAGE_RECORD_SIZE)?;
        self.data.get(base).copied()
    }

    pub fn effect_flags(&self, index: usize) -> Option<u8> {
        let base = index.checked_mul(DAMAGE_RECORD_SIZE)?;
        self.data.get(base.checked_add(4)?).copied()
    }
}
