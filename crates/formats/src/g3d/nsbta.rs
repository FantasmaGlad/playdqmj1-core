use alloc::vec::Vec;

use crate::error::{FormatError, read_u16_le, read_u32_le};
use crate::g3d::{NitroDict, NitroFile};

pub const BTA0_MAGIC: [u8; 4] = *b"BTA0";
pub const SRT0_MAGIC: [u8; 4] = *b"SRT0";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TexSrtAnimInfo<'a> {
    pub name: &'a str,
    pub frame_count: u16,
    pub flags: u16,
    pub raw: &'a [u8],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Nsbta<'a> {
    pub version: u16,
    animations: Vec<TexSrtAnimInfo<'a>>,
}

impl<'a> Nsbta<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self, FormatError> {
        let nitro = NitroFile::parse(data, BTA0_MAGIC, "NSBTA")?;
        let srt_block = nitro
            .find_block(SRT0_MAGIC)
            .ok_or(FormatError::InvalidMagic {
                expected: SRT0_MAGIC,
                actual: [0; 4],
            })?;
        let dict = NitroDict::parse(srt_block, 8, "SRT0")?;
        let mut animations = Vec::with_capacity(dict.len());
        for entry in dict.entries() {
            let offset = read_u32_le(entry.data, 0)? as usize;
            let raw = srt_block.get(offset..).ok_or(FormatError::InvalidBlock {
                format: "SRT0",
                offset,
                size: srt_block.len(),
            })?;
            if raw.len() < 8 {
                return Err(FormatError::Truncated {
                    expected: offset.saturating_add(8),
                    actual: srt_block.len(),
                });
            }
            animations.push(TexSrtAnimInfo {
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

    pub fn animations(&self) -> &[TexSrtAnimInfo<'a>] {
        &self.animations
    }
}
