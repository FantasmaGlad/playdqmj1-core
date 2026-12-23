use crate::error::{FormatError, read_u16_le};
use crate::tables::MagicTable;

pub const ENCT_MAGIC: [u8; 4] = *b"ENCT";

const TABLE: &str = "ENCT";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EncounterEntry<'a> {
    raw: &'a [u8],
    scenery: &'a str,
}

impl<'a> EncounterEntry<'a> {
    fn new(raw: &'a [u8]) -> Option<Self> {
        let name = raw[..8].split(|&byte| byte == 0).next()?;
        let scenery = core::str::from_utf8(name).ok()?;
        let named = !name.is_empty() && name.iter().all(u8::is_ascii_graphic);
        named.then_some(Self { raw, scenery })
    }

    pub fn scenery(&self) -> &'a str {
        self.scenery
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
        let table = MagicTable::parse(data, ENCT_MAGIC, TABLE)?;
        let nameless = |raw| EncounterEntry::new(raw).is_none();
        match table.iter().position(nameless) {
            Some(record) => Err(FormatError::InvalidName {
                table: TABLE,
                record,
            }),
            None => Ok(Self(table)),
        }
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn get(&self, index: usize) -> Option<EncounterEntry<'a>> {
        self.0.record(index).and_then(EncounterEntry::new)
    }
}
