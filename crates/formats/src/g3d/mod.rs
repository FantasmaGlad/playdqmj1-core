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
const DICT_NAME_LEN: usize = 16;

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
        let blocks = (0..count)
            .map(|idx| {
                let offset = read_u32_le(data, NITRO_HEADER_LEN + idx * 4)? as usize;
                sized_block(data, offset, format)
            })
            .collect::<Result<_, _>>()?;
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

fn sized_block<'a>(
    data: &'a [u8],
    offset: usize,
    format: &'static str,
) -> Result<&'a [u8], FormatError> {
    let invalid = |size| FormatError::InvalidBlock {
        format,
        offset,
        size,
    };
    let size_offset = offset.checked_add(4).ok_or_else(|| invalid(4))?;
    let size = read_u32_le(data, size_offset)? as usize;
    let end = offset.checked_add(size).ok_or_else(|| invalid(size))?;
    data.get(offset..end).ok_or_else(|| invalid(size))
}

fn entry_name(raw: &[u8; DICT_NAME_LEN]) -> &str {
    let end = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
    core::str::from_utf8(&raw[..end]).unwrap_or("")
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
        let truncated = |len: usize| FormatError::Truncated {
            expected: offset.saturating_add(len),
            actual: data.len(),
        };
        let base = data
            .get(offset..)
            .filter(|base| base.len() >= 8)
            .ok_or_else(|| truncated(8))?;
        let count = usize::from(base[1]);
        if count > MAX_DICT_ENTRIES {
            return Err(FormatError::TooManyRecords {
                table: format,
                count,
                max: MAX_DICT_ENTRIES,
            });
        }
        let records_header = usize::from(read_u16_le(base, 6)?);
        let record_size = usize::from(read_u16_le(base, records_header)?);
        let records_start = records_header + 4;
        let names_start = records_start + count * record_size;
        let names_end = names_start + count * DICT_NAME_LEN;
        let names = base
            .get(names_start..names_end)
            .ok_or_else(|| truncated(names_end))?;
        let entries = names
            .as_chunks()
            .0
            .iter()
            .enumerate()
            .map(|(idx, raw)| DictEntry {
                name: entry_name(raw),
                data: &base[records_start + idx * record_size..][..record_size],
            })
            .collect();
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
