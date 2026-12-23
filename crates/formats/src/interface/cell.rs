use crate::error::{FormatError, read_u16_le};

pub const MAX_CELLS: usize = 1_024;
pub const MAX_CELL_PARTS: usize = 128;
pub const MAX_CELL_ANIMATIONS: usize = 1_024;

const TABLE: &str = "cell bank";
const CELLS_START: usize = 4;
const SPECIAL_DRAWING: u16 = 0x3F00;
const PART_SIZES: [[(u8, u8); 4]; 3] = [
    [(8, 8), (16, 16), (32, 32), (64, 64)],
    [(16, 8), (32, 8), (32, 16), (64, 32)],
    [(8, 16), (8, 32), (16, 32), (32, 64)],
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CellPart {
    pub x: i16,
    pub y: i8,
    pub width: u8,
    pub height: u8,
    pub flip_x: bool,
    pub flip_y: bool,
    pub tile: u16,
    pub palette: u8,
}

impl CellPart {
    fn from_raw(raw: [u8; 6]) -> Option<Self> {
        let half = |at: usize| u16::from_le_bytes([raw[at], raw[at + 1]]);
        let (place, across, look) = (half(0), half(2), half(4));
        if place & SPECIAL_DRAWING != 0 {
            return None;
        }
        let sizes = PART_SIZES.get(usize::from(place >> 14))?;
        let (width, height) = sizes[usize::from(across >> 14)];
        Some(Self {
            x: (across << 7).cast_signed() >> 7,
            y: raw[0].cast_signed(),
            width,
            height,
            flip_x: across & 0x1000 != 0,
            flip_y: across & 0x2000 != 0,
            tile: look & 0x03FF,
            palette: (look >> 12) as u8,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AnimationFrame {
    pub cell: u16,
    pub duration: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CellAnimation<'a> {
    pub header: [u16; 2],
    frames: &'a [[u8; 4]],
}

impl CellAnimation<'_> {
    pub fn len(&self) -> usize {
        self.frames.len()
    }

    pub fn is_empty(&self) -> bool {
        self.frames.is_empty()
    }

    pub fn frame(&self, index: usize) -> Option<AnimationFrame> {
        let &[cell_low, cell_high, low, high] = self.frames.get(index)?;
        Some(AnimationFrame {
            cell: u16::from_le_bytes([cell_low, cell_high]),
            duration: u16::from_le_bytes([low, high]),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CellBank<'a> {
    cells: &'a [u8],
    cell_count: usize,
    animations: &'a [u8],
    animation_count: usize,
}

impl<'a> CellBank<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self, FormatError> {
        let animations_at = usize::from(read_u16_le(data, 0)?);
        let missing = |offset| FormatError::InvalidBlock {
            format: TABLE,
            offset,
            size: 0,
        };
        let animations = data.get(animations_at..);
        let animations = animations.ok_or(missing(animations_at))?;
        let bank = Self {
            cells: data.get(CELLS_START..).ok_or(missing(CELLS_START))?,
            cell_count: bounded(read_u16_le(data, 2)?, MAX_CELLS)?,
            animation_count: bounded(read_u16_le(animations, 0)?, MAX_CELL_ANIMATIONS)?,
            animations: &animations[2..],
        };
        for cell in 0..bank.cell_count {
            bank.check_cell(cell)?;
        }
        for animation in 0..bank.animation_count {
            bank.check_animation(animation)?;
        }
        Ok(bank)
    }

    pub fn cell_count(&self) -> usize {
        self.cell_count
    }

    pub fn animation_count(&self) -> usize {
        self.animation_count
    }

    pub fn cell(&self, index: usize) -> Option<impl Iterator<Item = CellPart> + use<'a>> {
        if index >= self.cell_count {
            return None;
        }
        let parts = self.parts(index).ok()?;
        Some(parts.iter().filter_map(|raw| CellPart::from_raw(*raw)))
    }

    pub fn animation(&self, index: usize) -> Option<CellAnimation<'a>> {
        if index >= self.animation_count {
            return None;
        }
        self.read_animation(index).ok()
    }

    fn parts(&self, index: usize) -> Result<&'a [[u8; 6]], FormatError> {
        let offset = usize::from(read_u16_le(self.cells, index * 2)?);
        let count = bounded(read_u16_le(self.cells, offset)?, MAX_CELL_PARTS)?;
        Ok(records(self.cells, offset + 2, count * 6)?.as_chunks().0)
    }

    fn read_animation(&self, index: usize) -> Result<CellAnimation<'a>, FormatError> {
        let offset = usize::from(read_u16_le(self.animations, index * 2)?);
        let half = |at| read_u16_le(self.animations, offset + at);
        let frames = usize::from(half(4)?) * 4;
        Ok(CellAnimation {
            header: [half(0)?, half(2)?],
            frames: records(self.animations, offset + 6, frames)?.as_chunks().0,
        })
    }

    fn check_cell(&self, cell: usize) -> Result<(), FormatError> {
        for raw in self.parts(cell)? {
            if CellPart::from_raw(*raw).is_none() {
                return Err(FormatError::UnknownRecord {
                    table: "cell part",
                    kind: u32::from(u16::from_le_bytes([raw[0], raw[1]])),
                });
            }
        }
        Ok(())
    }

    fn check_animation(&self, index: usize) -> Result<(), FormatError> {
        let animation = self.read_animation(index)?;
        let cells = (0..animation.len()).filter_map(|at| animation.frame(at));
        let highest = cells.map(|frame| usize::from(frame.cell)).max();
        match highest {
            Some(cell) if cell >= self.cell_count => Err(FormatError::InvalidField {
                table: TABLE,
                record: index,
                field: "animated cell",
                value: cell,
                max: self.cell_count.saturating_sub(1),
            }),
            _ => Ok(()),
        }
    }
}

fn bounded(count: u16, max: usize) -> Result<usize, FormatError> {
    let count = usize::from(count);
    if count > max {
        return Err(FormatError::TooManyRecords {
            table: TABLE,
            count,
            max,
        });
    }
    Ok(count)
}

fn records(data: &[u8], offset: usize, size: usize) -> Result<&[u8], FormatError> {
    data.get(offset..offset + size)
        .ok_or(FormatError::InvalidBlock {
            format: TABLE,
            offset,
            size,
        })
}
