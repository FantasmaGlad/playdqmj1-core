use alloc::vec::Vec;

use crate::error::{NdsError, read_u32_le, slice_range};

pub const FPK_MAGIC: &[u8; 4] = b"FPK\0";
pub const FPK_HEADER_SIZE: usize = 8;
pub const FPK_ENTRY_SIZE: usize = 40;
const FPK_NAME_SIZE: usize = 32;
pub const MAX_FPK_ENTRIES: usize = 8_192;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FpkEntry<'a> {
    pub name: &'a str,
    pub offset: u32,
    pub data: &'a [u8],
}

impl<'a> FpkEntry<'a> {
    fn parse(
        data: &'a [u8],
        index: usize,
        record: &'a [u8; FPK_ENTRY_SIZE],
    ) -> Result<Self, NdsError> {
        let raw_name = &record[..FPK_NAME_SIZE];
        let name_len = raw_name
            .iter()
            .position(|&b| b == 0)
            .unwrap_or(raw_name.len());
        let name =
            core::str::from_utf8(&raw_name[..name_len]).map_err(|_| NdsError::InvalidFileName)?;
        let offset = read_u32_le(record, FPK_NAME_SIZE)?;
        let size = read_u32_le(record, FPK_NAME_SIZE + 4)? as usize;
        let data = slice_range(data, "fpk_entry", offset as usize, size).map_err(|_| {
            NdsError::EntryOutOfBounds {
                index,
                offset: offset as usize,
                size,
            }
        })?;
        Ok(Self { name, offset, data })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FpkArchive<'a> {
    entries: Vec<FpkEntry<'a>>,
}

impl<'a> FpkArchive<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self, NdsError> {
        let head = data.get(..FPK_HEADER_SIZE).ok_or(NdsError::Truncated {
            expected: FPK_HEADER_SIZE,
            actual: data.len(),
        })?;
        let magic = [head[0], head[1], head[2], head[3]];
        if &magic != FPK_MAGIC {
            return Err(NdsError::InvalidMagic {
                expected: FPK_MAGIC,
                actual: magic,
            });
        }
        let count = read_u32_le(head, 4)? as usize;
        if count > MAX_FPK_ENTRIES {
            return Err(NdsError::TooManyEntries {
                section: "fpk",
                count,
                max: MAX_FPK_ENTRIES,
            });
        }
        let table_end = FPK_HEADER_SIZE + count * FPK_ENTRY_SIZE;
        let table = data
            .get(FPK_HEADER_SIZE..table_end)
            .ok_or(NdsError::Truncated {
                expected: table_end,
                actual: data.len(),
            })?;
        let entries = table
            .as_chunks()
            .0
            .iter()
            .enumerate()
            .map(|(index, record)| FpkEntry::parse(data, index, record))
            .collect::<Result<_, _>>()?;
        Ok(Self { entries })
    }

    pub fn entries(&self) -> &[FpkEntry<'a>] {
        &self.entries
    }

    pub fn get(&self, name: &str) -> Option<&FpkEntry<'a>> {
        self.entries.iter().find(|entry| entry.name == name)
    }
}
