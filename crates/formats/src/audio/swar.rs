use alloc::vec::Vec;

use crate::audio::{DATA_COUNT_OFFSET, DATA_MAGIC, record_table};
use crate::error::{FormatError, read_u16_le, read_u32_le};
use crate::nitro::NitroHeader;

pub const SWAR_MAGIC: [u8; 4] = *b"SWAR";
pub const MAX_WAVES: usize = 4_096;
const SWAV_HEADER_LEN: usize = 12;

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

impl<'a> Swav<'a> {
    fn parse(data: &'a [u8], start: usize, end: usize) -> Result<Self, FormatError> {
        let block = data
            .get(start..end)
            .filter(|block| block.len() >= SWAV_HEADER_LEN)
            .ok_or(FormatError::InvalidBlock {
                format: "SWAV",
                offset: start,
                size: end.saturating_sub(start),
            })?;
        Ok(Self {
            encoding: WaveEncoding::from_raw(block[0]),
            loops: block[1] != 0,
            sample_rate: read_u16_le(block, 2)?,
            timer: read_u16_le(block, 4)?,
            loop_start: read_u16_le(block, 6)?,
            non_loop_len: read_u32_le(block, 8)?,
            samples: &block[SWAV_HEADER_LEN..],
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Swar<'a> {
    pub version: u16,
    waves: Vec<Swav<'a>>,
}

impl<'a> Swar<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self, FormatError> {
        let header = NitroHeader::parse(data, SWAR_MAGIC, 60)?;
        let block = header.first_block(data, DATA_MAGIC, "SWAR")?;
        let offsets = record_table(block, DATA_COUNT_OFFSET, "SWAR", MAX_WAVES)?;
        let offset_of = |entry: &[u8; 4]| u32::from_le_bytes(*entry) as usize;
        let waves = offsets
            .iter()
            .enumerate()
            .map(|(idx, entry)| {
                let end = offsets.get(idx + 1).map_or(data.len(), offset_of);
                Swav::parse(data, offset_of(entry), end)
            })
            .collect::<Result<_, _>>()?;
        Ok(Self {
            version: header.version,
            waves,
        })
    }

    pub fn waves(&self) -> &[Swav<'a>] {
        &self.waves
    }
}
