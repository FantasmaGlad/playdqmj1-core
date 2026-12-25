use alloc::vec::Vec;

use crate::audio::wave::split_adpcm;
use crate::audio::{
    DATA_COUNT_OFFSET, DATA_MAGIC, FileLen, TABLE_START, check_count, record_table, table_file,
    word,
};
use crate::error::{FormatError, read_u16_le, read_u32_le};
use crate::nitro::NitroHeader;

pub const SWAR_MAGIC: [u8; 4] = *b"SWAR";
pub const MAX_WAVES: usize = 4_096;
const SWAV_HEADER_LEN: usize = 12;
const WORD_LEN: usize = 4;
const SHORTEST_WAVE: usize = 4 * WORD_LEN;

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

    fn to_raw(self) -> Result<u8, FormatError> {
        match self {
            Self::Pcm8 => Ok(0),
            Self::Pcm16 => Ok(1),
            Self::ImaAdpcm => Ok(2),
            Self::Unknown(kind) => Err(FormatError::UnknownRecord {
                table: "SWAV",
                kind: u32::from(kind),
            }),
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

    fn header(&self) -> Result<[u8; SWAV_HEADER_LEN], FormatError> {
        let encoding = self.encoding.to_raw()?;
        self.check_samples()?;
        let mut out = [0; SWAV_HEADER_LEN];
        out[0] = encoding;
        out[1] = u8::from(self.loops);
        out[2..4].copy_from_slice(&self.sample_rate.to_le_bytes());
        out[4..6].copy_from_slice(&self.timer.to_le_bytes());
        out[6..8].copy_from_slice(&self.loop_start.to_le_bytes());
        out[8..].copy_from_slice(&self.non_loop_len.to_le_bytes());
        Ok(out)
    }

    fn check_samples(&self) -> Result<(), FormatError> {
        let size = self.samples.len();
        if !size.is_multiple_of(WORD_LEN) {
            return Err(FormatError::InvalidAlignment {
                table: "SWAV",
                size,
                stride: WORD_LEN,
            });
        }
        if size < SHORTEST_WAVE {
            return Err(FormatError::Truncated {
                expected: SHORTEST_WAVE,
                actual: size,
            });
        }
        let start = usize::from(self.loop_start);
        let words = start.saturating_add(self.non_loop_len as usize);
        if words != size / WORD_LEN {
            return Err(FormatError::InvalidLength {
                table: "SWAV",
                expected: words.saturating_mul(WORD_LEN),
                actual: size,
            });
        }
        let is_adpcm = self.encoding == WaveEncoding::ImaAdpcm;
        if self.loops && (self.non_loop_len == 0 || is_adpcm && start == 0) {
            return Err(FormatError::InvalidBlock {
                format: "SWAV_loop",
                offset: start * WORD_LEN,
                size,
            });
        }
        if is_adpcm {
            split_adpcm(self.samples)?;
        }
        Ok(())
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

    pub const fn new(version: u16, waves: Vec<Swav<'a>>) -> Self {
        Self { version, waves }
    }

    pub fn encoded_len(&self) -> Result<usize, FormatError> {
        self.file_len().map(FileLen::get)
    }

    fn file_len(&self) -> Result<FileLen, FormatError> {
        check_count("SWAR", self.waves.len(), MAX_WAVES)?;
        let table = TABLE_START + self.waves.len() * 4;
        let sizes = self.waves.iter().map(|wave| wave.samples.len());
        let len = sizes.fold(table, |len, size| {
            len.saturating_add(SWAV_HEADER_LEN).saturating_add(size)
        });
        FileLen::new("SWAR", len)
    }

    pub fn to_bytes(&self) -> Result<Vec<u8>, FormatError> {
        let len = self.file_len()?;
        let mut start = TABLE_START + self.waves.len() * 4;
        let mut table = Vec::with_capacity(self.waves.len());
        let mut headers = Vec::with_capacity(self.waves.len());
        for wave in &self.waves {
            headers.push(wave.header()?);
            table.push(word("SWAR", start)?);
            start += SWAV_HEADER_LEN + wave.samples.len();
        }
        let mut out = table_file(SWAR_MAGIC, self.version, "SWAR", &table, len)?;
        for (header, wave) in headers.iter().zip(&self.waves) {
            out.extend(header);
            out.extend(wave.samples);
        }
        Ok(out)
    }

    pub fn waves(&self) -> &[Swav<'a>] {
        &self.waves
    }
}
