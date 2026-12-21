use crate::error::{FormatError, read_u32_le};
use crate::tables::MagicTable;

pub const ITEM_MAGIC: [u8; 4] = *b"ITEM";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ItemEntry<'a> {
    raw: &'a [u8],
}

impl<'a> ItemEntry<'a> {
    pub fn raw(&self) -> &'a [u8] {
        self.raw
    }

    pub fn min_effect(&self) -> u8 {
        self.raw.get(5).copied().unwrap_or(0)
    }

    pub fn max_effect(&self) -> u8 {
        self.raw.get(6).copied().unwrap_or(0)
    }

    pub fn buy_price(&self) -> u32 {
        read_u32_le(self.raw, 0x0C).unwrap_or(0)
    }

    pub fn sell_price(&self) -> u32 {
        read_u32_le(self.raw, 0x10).unwrap_or(0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ItemTable<'a>(MagicTable<'a, 92>);

impl<'a> ItemTable<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self, FormatError> {
        MagicTable::parse(data, ITEM_MAGIC, "ItemTbl").map(Self)
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn get(&self, index: usize) -> Option<ItemEntry<'a>> {
        self.0.record(index).map(|raw| ItemEntry { raw })
    }
}
