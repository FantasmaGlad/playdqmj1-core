use crate::error::{FormatError, read_u16_le};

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
