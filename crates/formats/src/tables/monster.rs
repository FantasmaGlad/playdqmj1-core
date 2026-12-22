use crate::error::{FormatError, read_u16_le};
use crate::tables::MagicTable;

pub const ENMY_KIND_MAGIC: [u8; 4] = *b"EKT\0";
pub const BTL_ENMY_MAGIC: [u8; 4] = *b"BEPT";
pub const FLD_ENMY_MAGIC: [u8; 4] = *b"FEPT";
pub const BTL_MSTR_MAGIC: [u8; 4] = *b"BMP\0";
pub const FLD_MSTR_MAGIC: [u8; 4] = *b"FMPT";
pub const ELEMENT_COUNT: usize = 30;
pub const STAT_LINE_LEN: usize = 6;
pub const GROWTH_BANDS: usize = 4;

fn stat_line(raw: &[u8], offset: usize) -> [u16; STAT_LINE_LEN] {
    core::array::from_fn(|stat| read_u16_le(raw, offset + 2 * stat).unwrap_or(0))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MaxStats {
    pub hp: u16,
    pub mp: u16,
    pub attack: u16,
    pub defense: u16,
    pub agility: u16,
    pub wisdom: u16,
}

impl MaxStats {
    pub const fn to_array(self) -> [u16; STAT_LINE_LEN] {
        [
            self.hp,
            self.mp,
            self.attack,
            self.defense,
            self.agility,
            self.wisdom,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MonsterSpecies<'a> {
    raw: &'a [u8],
}

impl<'a> MonsterSpecies<'a> {
    pub fn raw(&self) -> &'a [u8] {
        self.raw
    }

    pub fn library_number(&self) -> u8 {
        self.raw[0]
    }

    pub fn family(&self) -> u8 {
        self.raw[4] >> 4
    }

    pub fn weapon_types(&self) -> u8 {
        self.raw[0x0C] & 0x7F
    }

    pub fn innate_traits(&self) -> &'a [u8] {
        let traits = &self.raw[0x0D..0x12];
        let end = traits.iter().position(|&number| number == 0);
        &traits[..end.unwrap_or(traits.len())]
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

    pub fn growth_curves(&self) -> &'a [[u8; GROWTH_BANDS]] {
        self.raw[0x28..0x40].as_chunks().0
    }

    pub fn skill_group(&self) -> u8 {
        self.raw[0x40]
    }

    pub fn resistances(&self) -> [u8; ELEMENT_COUNT + 1] {
        let mut tiers = [0; ELEMENT_COUNT + 1];
        let pairs = tiers[1..].as_chunks_mut::<2>().0;
        for (pair, packed) in pairs.iter_mut().zip(&self.raw[0x44..0x53]) {
            *pair = [packed & 0x0F, packed >> 4];
        }
        tiers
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

    pub fn iter(&self) -> impl Iterator<Item = MonsterSpecies<'a>> + use<'a> {
        self.0.iter().map(|raw| MonsterSpecies { raw })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BattleEnemy<'a> {
    raw: &'a [u8],
}

impl<'a> BattleEnemy<'a> {
    pub fn raw(&self) -> &'a [u8] {
        self.raw
    }

    pub fn species_id(&self) -> u16 {
        read_u16_le(self.raw, 0).unwrap_or(0)
    }

    pub fn level(&self) -> u8 {
        self.raw[0x30]
    }

    pub fn stats(&self) -> [u16; STAT_LINE_LEN] {
        stat_line(self.raw, 0x34)
    }

    pub fn stat_offsets(&self) -> [i16; STAT_LINE_LEN] {
        stat_line(self.raw, 0x44).map(u16::cast_signed)
    }

    pub fn skill_groups(&self) -> [u8; 3] {
        [self.raw[0x54], self.raw[0x55], self.raw[0x56]]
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

    pub fn get(&self, index: usize) -> Option<BattleEnemy<'a>> {
        self.0.record(index).map(|raw| BattleEnemy { raw })
    }

    pub fn iter(&self) -> impl Iterator<Item = BattleEnemy<'a>> + use<'a> {
        self.0.iter().map(|raw| BattleEnemy { raw })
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
