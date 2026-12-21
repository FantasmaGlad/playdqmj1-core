pub mod gx;
pub mod model;
pub mod nsbca;
pub mod nsbma;
pub mod nsbmd;
pub mod nsbta;
pub mod nsbtx;
pub mod sbc;
pub mod texture;

use alloc::vec::Vec;

use crate::error::{FormatError, read_u16_le, read_u32_le};
use crate::nitro::{NITRO_HEADER_LEN, NitroHeader};

pub const MAX_NITRO_BLOCKS: usize = 16;
pub const MAX_DICT_ENTRIES: usize = 4_096;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NitroFile<'a> {
    pub header: NitroHeader,
    blocks: Vec<&'a [u8]>,
}

impl<'a> NitroFile<'a> {
    pub fn parse(
        data: &'a [u8],
        expected_magic: [u8; 4],
        format: &'static str,
    ) -> Result<Self, FormatError> {
        let header = NitroHeader::parse(data, expected_magic, NITRO_HEADER_LEN)?;
        let count = usize::from(header.block_count);
        if count == 0 || count > MAX_NITRO_BLOCKS {
            return Err(FormatError::TooManyRecords {
                table: format,
                count,
                max: MAX_NITRO_BLOCKS,
            });
        }
        let offsets_end = NITRO_HEADER_LEN + count * 4;
        if data.len() < offsets_end {
            return Err(FormatError::Truncated {
                expected: offsets_end,
                actual: data.len(),
            });
        }
        let mut blocks = Vec::with_capacity(count);
        for idx in 0..count {
            let offset = read_u32_le(data, NITRO_HEADER_LEN + idx * 4)? as usize;
            let size_off = offset.checked_add(4).ok_or(FormatError::InvalidBlock {
                format,
                offset,
                size: 4,
            })?;
            let size = read_u32_le(data, size_off)? as usize;
            let end = offset.checked_add(size).ok_or(FormatError::InvalidBlock {
                format,
                offset,
                size,
            })?;
            let slice = data.get(offset..end).ok_or(FormatError::InvalidBlock {
                format,
                offset,
                size,
            })?;
            blocks.push(slice);
        }
        Ok(Self { header, blocks })
    }

    pub fn blocks(&self) -> &[&'a [u8]] {
        &self.blocks
    }

    pub fn find_block(&self, magic: [u8; 4]) -> Option<&'a [u8]> {
        self.blocks
            .iter()
            .copied()
            .find(|block| block.get(0..4) == Some(magic.as_slice()))
    }

    pub fn require_block(
        &self,
        magic: [u8; 4],
        format: &'static str,
    ) -> Result<&'a [u8], FormatError> {
        self.find_block(magic)
            .ok_or(FormatError::MissingBlock { format, magic })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DictEntry<'a> {
    pub name: &'a str,
    pub data: &'a [u8],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NitroDict<'a> {
    entries: Vec<DictEntry<'a>>,
}

impl<'a> NitroDict<'a> {
    pub fn parse(data: &'a [u8], offset: usize, format: &'static str) -> Result<Self, FormatError> {
        let base = data.get(offset..).ok_or_else(|| FormatError::Truncated {
            expected: offset.saturating_add(8),
            actual: data.len(),
        })?;
        if base.len() < 8 {
            return Err(FormatError::Truncated {
                expected: offset.saturating_add(8),
                actual: data.len(),
            });
        }
        let count = usize::from(base[1]);
        if count > MAX_DICT_ENTRIES {
            return Err(FormatError::TooManyRecords {
                table: format,
                count,
                max: MAX_DICT_ENTRIES,
            });
        }
        let invalid = || FormatError::InvalidBlock {
            format,
            offset,
            size: base.len(),
        };
        let data_header_offset = usize::from(read_u16_le(base, 6)?);
        let entry_size = usize::from(read_u16_le(base, data_header_offset)?);
        let data_start = data_header_offset.checked_add(4).ok_or_else(invalid)?;
        let entries_bytes = count.checked_mul(entry_size).ok_or_else(invalid)?;
        let data_end = data_start.checked_add(entries_bytes).ok_or_else(invalid)?;
        let names_bytes = count.checked_mul(16).ok_or_else(invalid)?;
        let names_end = data_end.checked_add(names_bytes).ok_or_else(invalid)?;
        if base.len() < names_end {
            return Err(FormatError::Truncated {
                expected: offset.saturating_add(names_end),
                actual: data.len(),
            });
        }
        let mut entries = Vec::with_capacity(count);
        for idx in 0..count {
            let entry_off = data_start + idx * entry_size;
            let name_off = data_end + idx * 16;
            let raw_name = &base[name_off..name_off + 16];
            let end = raw_name.iter().position(|&b| b == 0).unwrap_or(16);
            let name = core::str::from_utf8(&raw_name[..end]).unwrap_or("");
            entries.push(DictEntry {
                name,
                data: &base[entry_off..entry_off + entry_size],
            });
        }
        Ok(Self { entries })
    }

    pub fn entries(&self) -> &[DictEntry<'a>] {
        &self.entries
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}
