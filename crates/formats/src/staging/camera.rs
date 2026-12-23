use crate::error::{FormatError, check_magic, read_u32_le};

pub const CAMERA_MAGIC: [u8; 4] = *b"CAN\0";
pub const CAMERA_HEADER_LEN: usize = 16;

const POINT_LEN: usize = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CameraFrame {
    pub eye_fx32: [i32; 3],
    pub target_fx32: [i32; 3],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CameraPath<'a> {
    eyes: &'a [[u8; POINT_LEN]],
    targets: &'a [[u8; POINT_LEN]],
}

impl<'a> CameraPath<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self, FormatError> {
        check_magic(data, CAMERA_MAGIC)?;
        let word = |offset| read_u32_le(data, offset).map(|word| word as usize);
        let frames = word(4)?;
        let path = Self {
            eyes: points(data, word(8)?, frames)?,
            targets: points(data, word(12)?, frames)?,
        };
        if path.is_empty() {
            return Err(FormatError::InvalidRecordCount {
                table: "camera path",
                declared: 0,
                actual: data.len().saturating_sub(CAMERA_HEADER_LEN) / (2 * POINT_LEN),
            });
        }
        Ok(path)
    }

    pub fn len(&self) -> usize {
        self.eyes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.eyes.is_empty()
    }

    pub fn frame(&self, index: usize) -> Option<CameraFrame> {
        Some(CameraFrame {
            eye_fx32: point(self.eyes.get(index)?),
            target_fx32: point(self.targets.get(index)?),
        })
    }
}

fn points(data: &[u8], offset: usize, frames: usize) -> Result<&[[u8; POINT_LEN]], FormatError> {
    let size = frames.saturating_mul(POINT_LEN);
    let outside = FormatError::InvalidBlock {
        format: "camera path",
        offset,
        size,
    };
    if offset < CAMERA_HEADER_LEN || !offset.is_multiple_of(4) {
        return Err(outside);
    }
    let end = offset.checked_add(size).ok_or(outside.clone())?;
    Ok(data.get(offset..end).ok_or(outside)?.as_chunks().0)
}

pub(super) fn point(raw: &[u8; POINT_LEN]) -> [i32; 3] {
    let [x0, x1, x2, x3, y0, y1, y2, y3, z0, z1, z2, z3] = *raw;
    [[x0, x1, x2, x3], [y0, y1, y2, y3], [z0, z1, z2, z3]].map(i32::from_le_bytes)
}
