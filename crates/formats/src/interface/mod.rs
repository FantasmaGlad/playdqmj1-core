pub mod cell;
pub mod font;
pub mod image;
pub mod stamp;

pub use cell::{AnimationFrame, CellAnimation, CellBank, CellPart};
pub use font::{Font, GlyphWidths, SignHeight};
pub use image::{Portrait, TileImage};
pub use stamp::{Stamp, StampSheet};

use crate::error::FormatError;
use crate::g2d::ncgr::RawTiles;
use crate::g2d::nclr::{ColorDepth, RawPalette};
use crate::g2d::nscr::RawScreen;

pub const CONSOLE_PARTS: usize = 13;
pub const FIGURE_PARTS: usize = 3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConsoleScreen<'a> {
    pub gauge_tiles: RawTiles<'a>,
    pub palette: RawPalette<'a>,
    pub screen: RawScreen<'a>,
    pub background_tiles: RawTiles<'a>,
    pub background: RawScreen<'a>,
    pub menu_tiles: RawTiles<'a>,
    pub stamps: [StampSheet<'a>; 4],
    pub sprite_tiles: RawTiles<'a>,
    pub sprite_palette: RawPalette<'a>,
    pub sprites: CellBank<'a>,
}

impl<'a> ConsoleScreen<'a> {
    pub fn parse(parts: &[&'a [u8]]) -> Result<Self, FormatError> {
        let parts: &[&[u8]; CONSOLE_PARTS] = exact_parts("console_data", parts)?;
        let tiles = |part: usize| RawTiles::parse(parts[part], ColorDepth::Bpp4);
        Ok(Self {
            gauge_tiles: tiles(0)?,
            palette: RawPalette::parse(parts[1])?,
            screen: RawScreen::parse(parts[2])?,
            background_tiles: tiles(3)?,
            background: RawScreen::parse(parts[4])?,
            menu_tiles: tiles(5)?,
            stamps: [
                StampSheet::parse(parts[6])?,
                StampSheet::parse(parts[7])?,
                StampSheet::parse(parts[8])?,
                StampSheet::parse(parts[9])?,
            ],
            sprite_tiles: tiles(10)?,
            sprite_palette: RawPalette::parse(parts[11])?,
            sprites: CellBank::parse(parts[12])?,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BattleFigures<'a> {
    pub tiles: RawTiles<'a>,
    pub palette: RawPalette<'a>,
    pub sprites: CellBank<'a>,
}

impl<'a> BattleFigures<'a> {
    pub fn parse(parts: &[&'a [u8]]) -> Result<Self, FormatError> {
        let [tiles, palette, sprites]: &[&[u8]; FIGURE_PARTS] = exact_parts("btl_data", parts)?;
        Ok(Self {
            tiles: RawTiles::parse(tiles, ColorDepth::Bpp4)?,
            palette: RawPalette::parse(palette)?,
            sprites: CellBank::parse(sprites)?,
        })
    }
}

fn exact_parts<'p, 'a, const N: usize>(
    table: &'static str,
    parts: &'p [&'a [u8]],
) -> Result<&'p [&'a [u8]; N], FormatError> {
    parts
        .try_into()
        .map_err(|_| FormatError::InvalidRecordCount {
            table,
            declared: N,
            actual: parts.len(),
        })
}
