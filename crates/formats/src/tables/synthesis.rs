use crate::error::FormatError;
use crate::tables::MagicTable;

pub const CHG_MNSTR_MAGIC: [u8; 4] = *b"ECM\0";
pub const CHG_CONTENT_MAGIC: [u8; 4] = *b"ECC\0";
pub const OMIAI_MAGIC: [u8; 4] = *b"OMI\0";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChgMnstrTable<'a>(MagicTable<'a, 68>);

impl<'a> ChgMnstrTable<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self, FormatError> {
        MagicTable::parse(data, CHG_MNSTR_MAGIC, "ChgMnstrTbl").map(Self)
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
pub struct ChgContentTable<'a>(MagicTable<'a, 36>);

impl<'a> ChgContentTable<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self, FormatError> {
        MagicTable::parse(data, CHG_CONTENT_MAGIC, "ChgContentTbl").map(Self)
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
pub struct OmiaiTable<'a>(MagicTable<'a, 32>);

impl<'a> OmiaiTable<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self, FormatError> {
        MagicTable::parse(data, OMIAI_MAGIC, "omiaitbl").map(Self)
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
