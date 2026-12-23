use crate::error::{FormatError, read_u16_le};
use crate::tables::MagicTable;

pub const MSTR_PTN_MAGIC: [u8; 4] = *b"MPTN";
pub const TEAM_PLACES: usize = 3;
pub const TEAM_CANDIDATES: usize = 5;

const TABLE: &str = "MstrPtnTbl";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Candidate {
    pub sheet: u16,
    pub weight: u8,
    pub repeats: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TeamPattern<'a> {
    raw: &'a [u8],
}

impl<'a> TeamPattern<'a> {
    pub fn raw(&self) -> &'a [u8] {
        self.raw
    }

    pub fn id(&self) -> u16 {
        read_u16_le(self.raw, 24).unwrap_or(0)
    }

    pub fn size(&self) -> u8 {
        self.raw[0]
    }

    pub fn imposed(&self, place: usize) -> Option<usize> {
        let rank = *self.raw[1..=TEAM_PLACES].get(place)?;
        usize::try_from(rank.cast_signed()).ok()
    }

    pub fn candidate(&self, rank: usize) -> Option<Candidate> {
        Some(Candidate {
            weight: *self.raw[4..4 + TEAM_CANDIDATES].get(rank)?,
            repeats: self.raw[9 + rank] != 0,
            sheet: read_u16_le(self.raw, 14 + rank * 2).ok()?,
        })
    }

    fn check(&self, record: usize) -> Result<(), FormatError> {
        let invalid = |field, value, max| {
            Err(FormatError::InvalidField {
                table: TABLE,
                record,
                field,
                value,
                max,
            })
        };
        if usize::from(self.size()) > TEAM_PLACES {
            return invalid("size", usize::from(self.size()), TEAM_PLACES);
        }
        let imposed = (0..TEAM_PLACES).filter_map(|place| self.imposed(place));
        match imposed.max() {
            Some(rank) if rank >= TEAM_CANDIDATES => {
                invalid("imposed rank", rank, TEAM_CANDIDATES - 1)
            }
            _ => Ok(()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MasterPatternTable<'a>(MagicTable<'a, 26>);

impl<'a> MasterPatternTable<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self, FormatError> {
        let table = Self(MagicTable::parse(data, MSTR_PTN_MAGIC, TABLE)?);
        for (record, pattern) in table.iter().enumerate() {
            pattern.check(record)?;
        }
        Ok(table)
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn get(&self, index: usize) -> Option<TeamPattern<'a>> {
        self.0.record(index).map(|raw| TeamPattern { raw })
    }

    pub fn iter(&self) -> impl Iterator<Item = TeamPattern<'a>> + use<'a> {
        self.0.iter().map(|raw| TeamPattern { raw })
    }

    pub fn find(&self, id: u16) -> Option<TeamPattern<'a>> {
        self.iter().find(|pattern| pattern.id() == id)
    }
}
