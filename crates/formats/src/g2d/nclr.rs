use crate::error::{FormatError, read_u16_le};
use crate::g2d::bgr555_to_rgba;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorDepth {
    Bpp4,
    Bpp8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RawPalette<'a> {
    bytes: &'a [u8],
}

impl<'a> RawPalette<'a> {
    pub fn parse(bytes: &'a [u8]) -> Result<Self, FormatError> {
        if bytes.is_empty() || !bytes.len().is_multiple_of(2) {
            return Err(FormatError::InvalidAlignment {
                table: "RawPalette",
                size: bytes.len(),
                stride: 2,
            });
        }
        Ok(Self { bytes })
    }

    pub fn color_count(&self) -> usize {
        self.bytes.len() / 2
    }

    pub fn color_rgba(&self, index: usize) -> Option<[u8; 4]> {
        let raw = read_u16_le(self.bytes, index.checked_mul(2)?).ok()?;
        Some(bgr555_to_rgba(raw, index != 0))
    }
}
