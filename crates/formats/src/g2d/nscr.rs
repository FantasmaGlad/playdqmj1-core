use crate::error::{FormatError, read_u16_le, read_u32_le};
use crate::g2d::parse_nitro_2d_section;

pub const NSCR_MAGIC: [u8; 4] = *b"RCSN";
pub const SCRN_MAGIC: [u8; 4] = *b"NRCS";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScreenEntry {
    pub tile_index: u16,
    pub flip_x: bool,
    pub flip_y: bool,
    pub palette_index: u8,
}

impl ScreenEntry {
    pub fn from_raw(raw: u16) -> Self {
        Self {
            tile_index: raw & 0x03FF,
            flip_x: (raw & 0x0400) != 0,
            flip_y: (raw & 0x0800) != 0,
            palette_index: ((raw >> 12) & 0x0F) as u8,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Nscr<'a> {
    pub width: u16,
    pub height: u16,
    entries: &'a [u8],
}

impl<'a> Nscr<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self, FormatError> {
        let block = parse_nitro_2d_section(data, NSCR_MAGIC, SCRN_MAGIC, "NSCR")?;
        if block.len() < 20 {
            return Err(FormatError::Truncated {
                expected: 20,
                actual: block.len(),
            });
        }
        let width = read_u16_le(block, 8)?;
        let height = read_u16_le(block, 10)?;
        let data_size = read_u32_le(block, 16)? as usize;
        let end = 20usize
            .checked_add(data_size)
            .ok_or(FormatError::InvalidBlock {
                format: "SCRN",
                offset: 20,
                size: data_size,
            })?;
        let entries = block.get(20..end).ok_or(FormatError::InvalidBlock {
            format: "SCRN",
            offset: 20,
            size: data_size,
        })?;
        Ok(Self {
            width,
            height,
            entries,
        })
    }

    pub fn entry_count(&self) -> usize {
        self.entries.len() / 2
    }

    pub fn get(&self, index: usize) -> Option<ScreenEntry> {
        let raw = read_u16_le(self.entries, index.checked_mul(2)?).ok()?;
        Some(ScreenEntry::from_raw(raw))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RawScreen<'a> {
    bytes: &'a [u8],
}

impl<'a> RawScreen<'a> {
    pub fn parse(bytes: &'a [u8]) -> Result<Self, FormatError> {
        if bytes.is_empty() || !bytes.len().is_multiple_of(2) {
            return Err(FormatError::InvalidAlignment {
                table: "RawScreen",
                size: bytes.len(),
                stride: 2,
            });
        }
        Ok(Self { bytes })
    }

    pub fn entry_count(&self) -> usize {
        self.bytes.len() / 2
    }

    pub fn get(&self, index: usize) -> Option<ScreenEntry> {
        let raw = read_u16_le(self.bytes, index.checked_mul(2)?).ok()?;
        Some(ScreenEntry::from_raw(raw))
    }
}
