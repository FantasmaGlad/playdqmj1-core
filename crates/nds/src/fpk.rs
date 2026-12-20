use alloc::vec::Vec;

use crate::error::{NdsError, read_u32_le, slice_range};

pub const FPK_MAGIC: &[u8; 4] = b"FPK\0";
pub const FPK_HEADER_SIZE: usize = 8;
pub const FPK_ENTRY_SIZE: usize = 40;
pub const MAX_FPK_ENTRIES: usize = 8_192;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FpkEntry<'a> {
    pub name: &'a str,
    pub offset: u32,
    pub data: &'a [u8],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FpkArchive<'a> {
    entries: Vec<FpkEntry<'a>>,
}

impl<'a> FpkArchive<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self, NdsError> {
        if data.len() < FPK_HEADER_SIZE {
            return Err(NdsError::Truncated {
                expected: FPK_HEADER_SIZE,
                actual: data.len(),
            });
        }
        let magic = [data[0], data[1], data[2], data[3]];
        if &magic != FPK_MAGIC {
            return Err(NdsError::InvalidMagic {
                expected: FPK_MAGIC,
                actual: magic,
            });
        }
        let count = read_u32_le(data, 4)? as usize;
        if count > MAX_FPK_ENTRIES {
            return Err(NdsError::TooManyEntries {
                section: "fpk",
                count,
                max: MAX_FPK_ENTRIES,
            });
        }
        let table_end = FPK_HEADER_SIZE
            .checked_add(
                count
                    .checked_mul(FPK_ENTRY_SIZE)
                    .ok_or(NdsError::TooManyEntries {
                        section: "fpk",
                        count,
                        max: MAX_FPK_ENTRIES,
                    })?,
            )
            .ok_or(NdsError::TooManyEntries {
                section: "fpk",
                count,
                max: MAX_FPK_ENTRIES,
            })?;
        if data.len() < table_end {
            return Err(NdsError::Truncated {
                expected: table_end,
                actual: data.len(),
            });
        }
        let mut entries = Vec::with_capacity(count);
        for index in 0..count {
            let base = FPK_HEADER_SIZE + index * FPK_ENTRY_SIZE;
            let raw_name = &data[base..base + 32];
            let name_len = raw_name
                .iter()
                .position(|&b| b == 0)
                .unwrap_or(raw_name.len());
            let name = core::str::from_utf8(&raw_name[..name_len])
                .map_err(|_| NdsError::InvalidFileName)?;
            let offset = read_u32_le(data, base + 32)?;
            let size = read_u32_le(data, base + 36)?;
            let payload =
                slice_range(data, "fpk_entry", offset as usize, size as usize).map_err(|_| {
                    NdsError::EntryOutOfBounds {
                        index,
                        offset: offset as usize,
                        size: size as usize,
                    }
                })?;
            entries.push(FpkEntry {
                name,
                offset,
                data: payload,
            });
        }
        Ok(Self { entries })
    }

    pub fn entries(&self) -> &[FpkEntry<'a>] {
        &self.entries
    }

    pub fn get(&self, name: &str) -> Option<&FpkEntry<'a>> {
        self.entries.iter().find(|entry| entry.name == name)
    }
}
