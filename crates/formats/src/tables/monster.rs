use crate::error::{FormatError, read_u16_le};
use crate::tables::MagicTable;

pub const ENMY_KIND_MAGIC: [u8; 4] = *b"EKT\0";
pub const BTL_ENMY_MAGIC: [u8; 4] = *b"BEPT";
pub const FLD_ENMY_MAGIC: [u8; 4] = *b"FEPT";
pub const BTL_MSTR_MAGIC: [u8; 4] = *b"BMP\0";
pub const FLD_MSTR_MAGIC: [u8; 4] = *b"FMPT";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MaxStats {
    pub hp: u16,
    pub mp: u16,
    pub attack: u16,
    pub defense: u16,
    pub agility: u16,
    pub wisdom: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MonsterSpecies<'a> {
    raw: &'a [u8],
}

impl<'a> MonsterSpecies<'a> {
    pub fn raw(&self) -> &'a [u8] {
        self.raw
    }

    pub fn species_id(&self) -> u16 {
        read_u16_le(self.raw, 0).unwrap_or(0)
    }

    pub fn max_stats(&self) -> MaxStats {
        MaxStats {
            hp: read_u16_le(self.raw, 0x1C).unwrap_or(0),
            mp: read_u16_le(self.raw, 0x1E).unwrap_or(0),
            attack: read_u16_le(self.raw, 0x20).unwrap_or(0),
            defense: read_u16_le(self.raw, 0x22).unwrap_or(0),
            agility: read_u16_le(self.raw, 0x24).unwrap_or(0),
            wisdom: read_u16_le(self.raw, 0x26).unwrap_or(0),
        }
    }

    pub fn resistances(&self) -> &'a [u8] {
        &self.raw[0x44..0x58]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MonsterSpeciesTable<'a>(MagicTable<'a, 136>);

impl<'a> MonsterSpeciesTable<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self, FormatError> {
        MagicTable::parse(data, ENMY_KIND_MAGIC, "EnmyKindTbl").map(Self)
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn get(&self, index: usize) -> Option<MonsterSpecies<'a>> {
        self.0.record(index).map(|raw| MonsterSpecies { raw })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BattleEnemyTable<'a>(MagicTable<'a, 88>);

impl<'a> BattleEnemyTable<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self, FormatError> {
        MagicTable::parse(data, BTL_ENMY_MAGIC, "BtlEnmyPrm").map(Self)
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn record(&self, index: usize) -> Option<&'a [u8]> {
        self.0.record(index)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FieldEnemyTable<'a>(MagicTable<'a, 32>);

impl<'a> FieldEnemyTable<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self, FormatError> {
        MagicTable::parse(data, FLD_ENMY_MAGIC, "FldEnmyPrm").map(Self)
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn record(&self, index: usize) -> Option<&'a [u8]> {
        self.0.record(index)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BattleMasterTable<'a>(MagicTable<'a, 20>);

impl<'a> BattleMasterTable<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self, FormatError> {
        MagicTable::parse(data, BTL_MSTR_MAGIC, "BtlMstrPrm").map(Self)
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn record(&self, index: usize) -> Option<&'a [u8]> {
        self.0.record(index)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FieldMasterTable<'a>(MagicTable<'a, 4>);

impl<'a> FieldMasterTable<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self, FormatError> {
        MagicTable::parse(data, FLD_MSTR_MAGIC, "FldMstrPrm").map(Self)
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn record(&self, index: usize) -> Option<&'a [u8]> {
        self.0.record(index)
    }
}
