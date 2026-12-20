use alloc::vec::Vec;

use crate::error::{NdsError, read_u32_le, slice_range};

pub const MAX_SUBPACK_ENTRIES: usize = 4_096;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubPack<'a> {
    entries: Vec<&'a [u8]>,
}

impl<'a> SubPack<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self, NdsError> {
        let count = read_u32_le(data, 0)? as usize;
        if count == 0 || count > MAX_SUBPACK_ENTRIES {
            return Err(NdsError::TooManyEntries {
                section: "subpack",
                count,
                max: MAX_SUBPACK_ENTRIES,
            });
        }
        let header_end = 4usize
            .checked_add(count.checked_mul(8).ok_or(NdsError::TooManyEntries {
                section: "subpack",
                count,
                max: MAX_SUBPACK_ENTRIES,
            })?)
            .ok_or(NdsError::TooManyEntries {
                section: "subpack",
                count,
                max: MAX_SUBPACK_ENTRIES,
            })?;
        if data.len() < header_end {
            return Err(NdsError::Truncated {
                expected: header_end,
                actual: data.len(),
            });
        }
        let mut entries = Vec::with_capacity(count);
        for index in 0..count {
            let base = 4 + index * 8;
            let rel_offset = read_u32_le(data, base)? as usize;
            let size = read_u32_le(data, base + 4)? as usize;
            let abs_offset =
                header_end
                    .checked_add(rel_offset)
                    .ok_or(NdsError::EntryOutOfBounds {
                        index,
                        offset: rel_offset,
                        size,
                    })?;
            let payload = slice_range(data, "subpack_entry", abs_offset, size).map_err(|_| {
                NdsError::EntryOutOfBounds {
                    index,
                    offset: abs_offset,
                    size,
                }
            })?;
            entries.push(payload);
        }
        Ok(Self { entries })
    }

    pub fn entries(&self) -> &[&'a [u8]] {
        &self.entries
    }
}
