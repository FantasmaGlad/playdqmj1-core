use alloc::vec::Vec;

use crate::error::{FormatError, read_u16_le, read_u32_le};
use crate::g3d::{NitroDict, NitroFile};

pub const BCA0_MAGIC: [u8; 4] = *b"BCA0";
pub const JNT0_MAGIC: [u8; 4] = *b"JNT0";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JointAnimInfo<'a> {
    pub name: &'a str,
    pub frame_count: u16,
    pub node_count: u16,
    pub flags: u32,
    pub raw: &'a [u8],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Nsbca<'a> {
    pub version: u16,
    animations: Vec<JointAnimInfo<'a>>,
}

impl<'a> Nsbca<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self, FormatError> {
        let nitro = NitroFile::parse(data, BCA0_MAGIC, "NSBCA")?;
        let jnt_block = nitro
            .find_block(JNT0_MAGIC)
            .ok_or(FormatError::InvalidMagic {
                expected: JNT0_MAGIC,
                actual: [0; 4],
            })?;
        let dict = NitroDict::parse(jnt_block, 8, "JNT0")?;
        let mut animations = Vec::with_capacity(dict.len());
        for entry in dict.entries() {
            let offset = read_u32_le(entry.data, 0)? as usize;
            let raw = jnt_block.get(offset..).ok_or(FormatError::InvalidBlock {
                format: "JNT0",
                offset,
                size: jnt_block.len(),
            })?;
            if raw.len() < 16 {
                return Err(FormatError::Truncated {
                    expected: offset.saturating_add(16),
                    actual: jnt_block.len(),
                });
            }
            animations.push(JointAnimInfo {
                name: entry.name,
                frame_count: read_u16_le(raw, 4)?,
                node_count: read_u16_le(raw, 6)?,
                flags: read_u32_le(raw, 8)?,
                raw,
            });
        }
        Ok(Self {
            version: nitro.header.version,
            animations,
        })
    }

    pub fn animations(&self) -> &[JointAnimInfo<'a>] {
        &self.animations
    }
}
