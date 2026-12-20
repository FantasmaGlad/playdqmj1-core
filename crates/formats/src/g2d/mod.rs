pub mod ncgr;
pub mod nclr;
pub mod nscr;

use crate::error::{FormatError, check_magic, read_u16_le, read_u32_le};

pub const NITRO_2D_BOM: u16 = 0xFEFF;

pub fn bgr555_to_rgba(raw: u16, opaque: bool) -> [u8; 4] {
    let r5 = (raw & 0x1F) as u8;
    let g5 = ((raw >> 5) & 0x1F) as u8;
    let b5 = ((raw >> 10) & 0x1F) as u8;
    let r = (r5 << 3) | (r5 >> 2);
    let g = (g5 << 3) | (g5 >> 2);
    let b = (b5 << 3) | (b5 >> 2);
    let a = if opaque { 255 } else { 0 };
    [r, g, b, a]
}

pub(crate) fn parse_nitro_2d_section<'a>(
    data: &'a [u8],
    file_magic: [u8; 4],
    section_magic: [u8; 4],
    format: &'static str,
) -> Result<&'a [u8], FormatError> {
    check_magic(data, file_magic)?;
    if data.len() < 16 {
        return Err(FormatError::Truncated {
            expected: 16,
            actual: data.len(),
        });
    }
    let bom = read_u16_le(data, 4)?;
    if bom != NITRO_2D_BOM {
        return Err(FormatError::InvalidBom(bom));
    }
    let header_size = usize::from(read_u16_le(data, 12)?);
    let section_count = usize::from(read_u16_le(data, 14)?);
    let mut pos = header_size;
    for _ in 0..section_count {
        let head = data.get(pos..pos + 8).ok_or(FormatError::InvalidBlock {
            format,
            offset: pos,
            size: 8,
        })?;
        let magic = [head[0], head[1], head[2], head[3]];
        let size = read_u32_le(data, pos + 4)? as usize;
        if size < 8 {
            return Err(FormatError::InvalidBlock {
                format,
                offset: pos,
                size,
            });
        }
        let end = pos.checked_add(size).ok_or(FormatError::InvalidBlock {
            format,
            offset: pos,
            size,
        })?;
        let block = data.get(pos..end).ok_or(FormatError::InvalidBlock {
            format,
            offset: pos,
            size,
        })?;
        if magic == section_magic {
            return Ok(block);
        }
        pos = end;
    }
    Err(FormatError::InvalidMagic {
        expected: section_magic,
        actual: [0; 4],
    })
}
