use crate::error::{FormatError, read_u16_le};
use crate::tables::MagicTable;

pub const ENCT_MAGIC: [u8; 4] = *b"ENCT";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EncounterEntry<'a> {
    raw: &'a [u8],
}

impl<'a> EncounterEntry<'a> {
    pub fn scenery(&self) -> &str {
        let bytes = &self.raw[0..8];
        let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
        core::str::from_utf8(&bytes[..end]).unwrap_or("")
    }

    pub fn terrain(&self) -> u8 {
        self.raw[8]
    }

    pub fn is_night(&self) -> bool {
        self.raw[9] != 0
    }

    pub fn zone(&self) -> u16 {
        read_u16_le(self.raw, 10).unwrap_or(0)
    }

    pub fn scheme(&self) -> u16 {
        read_u16_le(self.raw, 12).unwrap_or(0)
    }

    pub fn variant(&self) -> u8 {
        self.raw[14]
    }

    pub fn raw(&self) -> &'a [u8] {
        self.raw
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EncounterTable<'a>(MagicTable<'a, 16>);

impl<'a> EncounterTable<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self, FormatError> {
        MagicTable::parse(data, ENCT_MAGIC, "ENCT").map(Self)
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn get(&self, index: usize) -> Option<EncounterEntry<'a>> {
        self.0.record(index).map(|raw| EncounterEntry { raw })
    }
}
