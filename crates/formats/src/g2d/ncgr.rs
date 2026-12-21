use crate::error::{FormatError, read_u16_le, read_u32_le};
use crate::g2d::nclr::ColorDepth;
use crate::g2d::parse_nitro_2d_section;

pub const NCGR_MAGIC: [u8; 4] = *b"RGCN";
pub const CHAR_MAGIC: [u8; 4] = *b"RAHC";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ncgr<'a> {
    pub tiles_y: u16,
    pub tiles_x: u16,
    pub depth: ColorDepth,
    tiles: &'a [u8],
}

impl<'a> Ncgr<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self, FormatError> {
        let block = parse_nitro_2d_section(data, NCGR_MAGIC, CHAR_MAGIC, "NCGR")?;
        if block.len() < 32 {
            return Err(FormatError::Truncated {
                expected: 32,
                actual: block.len(),
            });
        }
        let tiles_y = read_u16_le(block, 8)?;
        let tiles_x = read_u16_le(block, 10)?;
        let fmt = read_u32_le(block, 12)?;
        let depth = if fmt == 4 {
            ColorDepth::Bpp8
        } else {
            ColorDepth::Bpp4
        };
        let tile_size = read_u32_le(block, 24)? as usize;
        let raw_offset = read_u32_le(block, 28)? as usize;
        let tile_offset = raw_offset.checked_add(8).ok_or(FormatError::InvalidBlock {
            format: "CHAR",
            offset: raw_offset,
            size: tile_size,
        })?;
        let end = tile_offset
            .checked_add(tile_size)
            .ok_or(FormatError::InvalidBlock {
                format: "CHAR",
                offset: tile_offset,
                size: tile_size,
            })?;
        let tiles = block
            .get(tile_offset..end)
            .ok_or(FormatError::InvalidBlock {
                format: "CHAR",
                offset: tile_offset,
                size: tile_size,
            })?;
        Ok(Self {
            tiles_y,
            tiles_x,
            depth,
            tiles,
        })
    }

    pub fn tile_bytes(&self) -> &'a [u8] {
        self.tiles
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RawTiles<'a> {
    pub depth: ColorDepth,
    bytes: &'a [u8],
}

impl<'a> RawTiles<'a> {
    pub fn parse(bytes: &'a [u8], depth: ColorDepth) -> Result<Self, FormatError> {
        let stride = match depth {
            ColorDepth::Bpp4 => 32,
            ColorDepth::Bpp8 => 64,
        };
        if bytes.is_empty() || !bytes.len().is_multiple_of(stride) {
            return Err(FormatError::InvalidAlignment {
                table: "RawTiles",
                size: bytes.len(),
                stride,
            });
        }
        Ok(Self { depth, bytes })
    }

    pub fn tile_count(&self) -> usize {
        let stride = match self.depth {
            ColorDepth::Bpp4 => 32,
            ColorDepth::Bpp8 => 64,
        };
        self.bytes.len() / stride
    }

    pub fn as_bytes(&self) -> &'a [u8] {
        self.bytes
    }
}
