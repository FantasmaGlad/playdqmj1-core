use alloc::vec::Vec;

use crate::error::{FormatError, read_u16_le, read_u32_le};
use crate::g3d::{NitroDict, NitroFile};

pub const BMA0_MAGIC: [u8; 4] = *b"BMA0";
pub const MAT0_MAGIC: [u8; 4] = *b"MAT0";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MatAnimInfo<'a> {
    pub name: &'a str,
    pub frame_count: u16,
    pub flags: u16,
    pub raw: &'a [u8],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Nsbma<'a> {
    pub version: u16,
    animations: Vec<MatAnimInfo<'a>>,
}

impl<'a> Nsbma<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self, FormatError> {
        let nitro = NitroFile::parse(data, BMA0_MAGIC, "NSBMA")?;
        let mat_block = nitro
            .find_block(MAT0_MAGIC)
            .ok_or(FormatError::InvalidMagic {
                expected: MAT0_MAGIC,
                actual: [0; 4],
            })?;
        let dict = NitroDict::parse(mat_block, 8, "MAT0")?;
        let mut animations = Vec::with_capacity(dict.len());
        for entry in dict.entries() {
            let offset = read_u32_le(entry.data, 0)? as usize;
            let raw = mat_block.get(offset..).ok_or(FormatError::InvalidBlock {
                format: "MAT0",
                offset,
                size: mat_block.len(),
            })?;
            if raw.len() < 8 {
                return Err(FormatError::Truncated {
                    expected: offset.saturating_add(8),
                    actual: mat_block.len(),
                });
            }
            animations.push(MatAnimInfo {
                name: entry.name,
                frame_count: read_u16_le(raw, 4)?,
                flags: read_u16_le(raw, 6)?,
                raw,
            });
        }
        Ok(Self {
            version: nitro.header.version,
            animations,
        })
    }

    pub fn animations(&self) -> &[MatAnimInfo<'a>] {
        &self.animations
    }
}
