use crate::error::FormatError;
use crate::interface::image::{TILE_BYTES, TileImage};
use crate::text::GLYPH_COUNT;

const INSERT: u8 = 0xD0;
const INSERT_WIDTH: u8 = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignHeight {
    One = 1,
    Two = 2,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Font<'a> {
    data: &'a [u8],
    height: SignHeight,
}

impl<'a> Font<'a> {
    pub fn parse(data: &'a [u8], height: SignHeight) -> Result<Self, FormatError> {
        let expected = Self::byte_len(height);
        if data.len() != expected {
            return Err(FormatError::InvalidLength {
                table: "font",
                expected,
                actual: data.len(),
            });
        }
        Ok(Self { data, height })
    }

    pub const fn byte_len(height: SignHeight) -> usize {
        GLYPH_COUNT * height as usize * TILE_BYTES
    }

    pub fn sign(&self, code: u8) -> Option<TileImage<'a>> {
        let len = self.height as usize * TILE_BYTES;
        let start = usize::from(code) * len;
        TileImage::parse(self.data.get(start..start + len)?, 1).ok()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GlyphWidths<'a> {
    widths: &'a [u8; GLYPH_COUNT],
}

impl<'a> GlyphWidths<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self, FormatError> {
        let widths = data.try_into().map_err(|_| FormatError::InvalidLength {
            table: "glyph widths",
            expected: GLYPH_COUNT,
            actual: data.len(),
        })?;
        Ok(Self { widths })
    }

    pub fn advance(&self, code: u8) -> u8 {
        match self.widths.get(usize::from(code)) {
            Some(&width) => width,
            None if code == INSERT => INSERT_WIDTH,
            None => 0,
        }
    }
}
