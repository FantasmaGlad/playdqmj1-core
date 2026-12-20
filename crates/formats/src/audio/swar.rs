use alloc::vec::Vec;

use crate::error::{FormatError, check_magic, read_u16_le, read_u32_le};

pub const SWAR_MAGIC: [u8; 4] = *b"SWAR";
pub const DATA_MAGIC: [u8; 4] = *b"DATA";
pub const MAX_WAVES: usize = 4_096;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaveEncoding {
    Pcm8,
    Pcm16,
    ImaAdpcm,
    Unknown(u8),
}

impl WaveEncoding {
    pub fn from_raw(value: u8) -> Self {
        match value {
            0 => Self::Pcm8,
            1 => Self::Pcm16,
            2 => Self::ImaAdpcm,
            other => Self::Unknown(other),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Swav<'a> {
    pub encoding: WaveEncoding,
    pub loops: bool,
    pub sample_rate: u16,
    pub timer: u16,
    pub loop_start: u16,
    pub non_loop_len: u32,
    pub samples: &'a [u8],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Swar<'a> {
    pub version: u16,
    waves: Vec<Swav<'a>>,
}

impl<'a> Swar<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self, FormatError> {
        check_magic(data, SWAR_MAGIC)?;
        if data.len() < 60 {
            return Err(FormatError::Truncated {
                expected: 60,
                actual: data.len(),
            });
        }
        let bom = read_u16_le(data, 4)?;
        if bom != 0xFEFF {
            return Err(FormatError::InvalidBom(bom));
        }
        let version = read_u16_le(data, 6)?;
        let header_size = usize::from(read_u16_le(data, 12)?);
        let data_block = data.get(header_size..).ok_or(FormatError::InvalidBlock {
            format: "SWAR",
            offset: header_size,
            size: 0,
        })?;
        check_magic(data_block, DATA_MAGIC)?;
        let count = read_u32_le(data_block, 40)? as usize;
        if count > MAX_WAVES {
            return Err(FormatError::TooManyRecords {
                table: "SWAR",
                count,
                max: MAX_WAVES,
            });
        }
        let offsets_start = header_size + 44;
        let offsets_end = offsets_start + count * 4;
        if data.len() < offsets_end {
            return Err(FormatError::Truncated {
                expected: offsets_end,
                actual: data.len(),
            });
        }
        let mut offsets = Vec::with_capacity(count);
        for idx in 0..count {
            offsets.push(read_u32_le(data, offsets_start + idx * 4)? as usize);
        }
        let mut waves = Vec::with_capacity(count);
        for (idx, &start) in offsets.iter().enumerate() {
            let end = offsets.get(idx + 1).copied().unwrap_or(data.len());
            if start > end || end > data.len() || end - start < 12 {
                return Err(FormatError::InvalidBlock {
                    format: "SWAV",
                    offset: start,
                    size: end.saturating_sub(start),
                });
            }
            let block = &data[start..end];
            waves.push(Swav {
                encoding: WaveEncoding::from_raw(block[0]),
                loops: block[1] != 0,
                sample_rate: read_u16_le(block, 2)?,
                timer: read_u16_le(block, 4)?,
                loop_start: read_u16_le(block, 6)?,
                non_loop_len: read_u32_le(block, 8)?,
                samples: &block[12..],
            });
        }
        Ok(Self { version, waves })
    }

    pub fn waves(&self) -> &[Swav<'a>] {
        &self.waves
    }
}
