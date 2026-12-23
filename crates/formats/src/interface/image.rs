use crate::error::FormatError;
use crate::g2d::nclr::RawPalette;

pub const TILE_SIDE: usize = 8;
pub const TILE_BYTES: usize = 32;
pub const PORTRAIT_COLUMNS: usize = 3;
pub const PORTRAIT_BYTES: usize = PORTRAIT_COLUMNS * PORTRAIT_COLUMNS * TILE_BYTES;
pub const PORTRAIT_PALETTE_BYTES: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TileImage<'a> {
    tiles: &'a [[u8; TILE_BYTES]],
    columns: usize,
}

impl<'a> TileImage<'a> {
    pub fn parse(data: &'a [u8], columns: usize) -> Result<Self, FormatError> {
        let stride = columns.saturating_mul(TILE_BYTES);
        if data.is_empty() || stride == 0 || !data.len().is_multiple_of(stride) {
            return Err(FormatError::InvalidAlignment {
                table: "tile image",
                size: data.len(),
                stride,
            });
        }
        Ok(Self {
            tiles: data.as_chunks().0,
            columns,
        })
    }

    pub fn width(&self) -> usize {
        self.columns * TILE_SIDE
    }

    pub fn height(&self) -> usize {
        self.tiles.len() / self.columns * TILE_SIDE
    }

    pub fn color_index(&self, x: usize, y: usize) -> Option<u8> {
        if x >= self.width() || y >= self.height() {
            return None;
        }
        let tile = self
            .tiles
            .get(y / TILE_SIDE * self.columns + x / TILE_SIDE)?;
        let pair = tile[y % TILE_SIDE * 4 + x % TILE_SIDE / 2];
        Some(if x.is_multiple_of(2) {
            pair & 0x0F
        } else {
            pair >> 4
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Portrait<'a> {
    pub image: TileImage<'a>,
    pub palette: RawPalette<'a>,
}

impl<'a> Portrait<'a> {
    pub fn parse(tiles: &'a [u8], palette: &'a [u8]) -> Result<Self, FormatError> {
        for (table, data, expected) in [
            ("portrait tiles", tiles, PORTRAIT_BYTES),
            ("portrait palette", palette, PORTRAIT_PALETTE_BYTES),
        ] {
            if data.len() != expected {
                return Err(FormatError::InvalidLength {
                    table,
                    expected,
                    actual: data.len(),
                });
            }
        }
        Ok(Self {
            image: TileImage::parse(tiles, PORTRAIT_COLUMNS)?,
            palette: RawPalette::parse(palette)?,
        })
    }
}
