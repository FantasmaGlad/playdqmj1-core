use crate::error::{FormatError, read_u16_le};
use crate::g2d::nscr::ScreenEntry;

pub const MAX_STAMPS: usize = 256;

const TABLE: &str = "stamp sheet";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stamp<'a> {
    columns: usize,
    entries: &'a [[u8; 2]],
}

impl Stamp<'_> {
    pub fn columns(&self) -> usize {
        self.columns
    }

    pub fn rows(&self) -> usize {
        self.entries.len() / self.columns
    }

    pub fn entry(&self, column: usize, row: usize) -> Option<ScreenEntry> {
        if column >= self.columns {
            return None;
        }
        let index = row.checked_mul(self.columns)?.checked_add(column)?;
        let raw = self.entries.get(index)?;
        Some(ScreenEntry::from_raw(u16::from_le_bytes(*raw)))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StampSheet<'a> {
    data: &'a [u8],
    count: usize,
}

impl<'a> StampSheet<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self, FormatError> {
        let count = usize::from(read_u16_le(data, 0)?);
        if count > MAX_STAMPS {
            return Err(FormatError::TooManyRecords {
                table: TABLE,
                count,
                max: MAX_STAMPS,
            });
        }
        let sheet = Self { data, count };
        for index in 0..count {
            sheet.read(index)?;
        }
        Ok(sheet)
    }

    pub fn len(&self) -> usize {
        self.count
    }

    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    pub fn get(&self, index: usize) -> Option<Stamp<'a>> {
        if index >= self.count {
            return None;
        }
        self.read(index).ok()
    }

    fn read(&self, index: usize) -> Result<Stamp<'a>, FormatError> {
        let offset = usize::from(read_u16_le(self.data, 2 + index * 2)?);
        let [columns, rows] = read_u16_le(self.data, offset)?.to_le_bytes();
        let columns = usize::from(columns);
        let size = columns * usize::from(rows) * 2;
        let start = offset + 2;
        match self.data.get(start..start + size) {
            Some(entries) if size != 0 => Ok(Stamp {
                columns,
                entries: entries.as_chunks().0,
            }),
            _ => Err(FormatError::InvalidBlock {
                format: TABLE,
                offset,
                size,
            }),
        }
    }
}
