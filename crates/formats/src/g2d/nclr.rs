use crate::error::{FormatError, read_u16_le, read_u32_le};
use crate::g2d::{bgr555_to_rgba, parse_nitro_2d_section};

pub const NCLR_MAGIC: [u8; 4] = *b"RLCN";
pub const PLTT_MAGIC: [u8; 4] = *b"TTLP";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorDepth {
    Bpp4,
    Bpp8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Nclr<'a> {
    pub depth: ColorDepth,
    colors: &'a [u8],
}

impl<'a> Nclr<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self, FormatError> {
        let block = parse_nitro_2d_section(data, NCLR_MAGIC, PLTT_MAGIC, "NCLR")?;
        if block.len() < 24 {
            return Err(FormatError::Truncated {
                expected: 24,
                actual: block.len(),
            });
        }
        let fmt = read_u32_le(block, 8)?;
        let depth = if fmt == 4 {
            ColorDepth::Bpp8
        } else {
            ColorDepth::Bpp4
        };
        let pal_size = read_u32_le(block, 16)? as usize;
        let raw_offset = read_u32_le(block, 20)? as usize;
        let pal_offset = raw_offset.checked_add(8).ok_or(FormatError::InvalidBlock {
            format: "PLTT",
            offset: raw_offset,
            size: pal_size,
        })?;
        let end = pal_offset
            .checked_add(pal_size)
            .ok_or(FormatError::InvalidBlock {
                format: "PLTT",
                offset: pal_offset,
                size: pal_size,
            })?;
        let colors = block
            .get(pal_offset..end)
            .ok_or(FormatError::InvalidBlock {
                format: "PLTT",
                offset: pal_offset,
                size: pal_size,
            })?;
        Ok(Self { depth, colors })
    }

    pub fn color_count(&self) -> usize {
        self.colors.len() / 2
    }

    pub fn color_rgba(&self, index: usize) -> Option<[u8; 4]> {
        let raw = read_u16_le(self.colors, index.checked_mul(2)?).ok()?;
        Some(bgr555_to_rgba(raw, index != 0))
    }

    pub fn raw_colors(&self) -> &'a [u8] {
        self.colors
    }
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
