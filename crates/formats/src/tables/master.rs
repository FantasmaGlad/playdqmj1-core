use crate::error::{FormatError, read_u16_le, read_u32_le};
use crate::tables::MagicTable;

pub const BTL_MSTR_MAGIC: [u8; 4] = *b"BMP\0";
pub const FLD_MSTR_MAGIC: [u8; 4] = *b"FMPT";
pub const MASTER_ITEM_RULES: usize = 14;
pub const MASTER_ITEM_RULES_LEN: usize = MASTER_ITEM_RULES * 2;

const UNSET: u8 = 0xFF;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FieldMaster<'a> {
    raw: &'a [u8],
}

impl<'a> FieldMaster<'a> {
    pub fn raw(&self) -> &'a [u8] {
        self.raw
    }

    pub fn model(&self) -> u8 {
        self.raw[0]
    }

    pub fn speech_family(&self) -> u8 {
        self.raw[1]
    }

    pub fn pattern_id(&self) -> u16 {
        read_u16_le(self.raw, 2).unwrap_or(0)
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

    pub fn get(&self, index: usize) -> Option<FieldMaster<'a>> {
        self.0.record(index).map(|raw| FieldMaster { raw })
    }

    pub fn iter(&self) -> impl Iterator<Item = FieldMaster<'a>> + use<'a> {
        self.0.iter().map(|raw| FieldMaster { raw })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BattleMaster<'a> {
    raw: &'a [u8],
}

impl<'a> BattleMaster<'a> {
    pub fn raw(&self) -> &'a [u8] {
        self.raw
    }

    pub fn model(&self) -> u8 {
        self.raw[0]
    }

    pub fn scout_habit(&self) -> Option<u8> {
        Some(self.raw[4]).filter(|&habit| habit != UNSET)
    }

    pub fn item_rule(&self) -> Option<u8> {
        Some(self.raw[5]).filter(|&rule| rule != UNSET)
    }

    pub fn drop_rate(&self) -> u8 {
        self.raw[9]
    }

    pub fn drop_item(&self) -> u8 {
        self.raw[10]
    }

    pub fn gold(&self) -> u32 {
        read_u32_le(self.raw, 12).unwrap_or(0)
    }

    pub fn monster_marks(&self) -> [u8; 3] {
        [self.raw[16], self.raw[17], self.raw[18]]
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

    pub fn get(&self, index: usize) -> Option<BattleMaster<'a>> {
        self.0.record(index).map(|raw| BattleMaster { raw })
    }

    pub fn iter(&self) -> impl Iterator<Item = BattleMaster<'a>> + use<'a> {
        self.0.iter().map(|raw| BattleMaster { raw })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MasterItemRules<'a> {
    rules: &'a [[u8; 2]],
}

impl<'a> MasterItemRules<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self, FormatError> {
        if data.len() != MASTER_ITEM_RULES_LEN {
            return Err(FormatError::InvalidLength {
                table: "master item rules",
                expected: MASTER_ITEM_RULES_LEN,
                actual: data.len(),
            });
        }
        Ok(Self {
            rules: data.as_chunks().0,
        })
    }

    pub fn items(&self, rule: u8) -> Option<[u8; 2]> {
        self.rules.get(usize::from(rule)).copied()
    }
}
