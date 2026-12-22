pub mod index;
pub mod sbnk;
pub mod sseq;
pub mod swar;
pub mod wave;

pub use index::SdatIndex;

use alloc::string::String;

use crate::error::{FormatError, read_u32_le};

pub const SDAT_MAGIC: [u8; 4] = *b"SDAT";
pub const SYMB_MAGIC: [u8; 4] = *b"SYMB";
pub const INFO_MAGIC: [u8; 4] = *b"INFO";
pub const FAT_MAGIC: [u8; 4] = *b"FAT ";
pub const DATA_MAGIC: [u8; 4] = *b"DATA";
pub const MAX_SDAT_RECORDS: usize = 8_192;
pub const SDAT_HEADER_LEN: usize = 0x40;
const DATA_COUNT_OFFSET: usize = 40;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SeqInfo {
    pub file_id: u16,
    pub bank_id: u16,
    pub volume: u8,
    pub channel_priority: u8,
    pub player_priority: u8,
    pub player_id: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BankInfo {
    pub file_id: u16,
    pub wave_archives: [u16; 4],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WaveArcInfo {
    pub file_id: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StrmInfo {
    pub file_id: u16,
    pub volume: u8,
    pub priority: u8,
    pub player_id: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SdatFatEntry {
    pub offset: u32,
    pub size: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sdat<'a> {
    data: &'a [u8],
    index: SdatIndex,
}

impl<'a> Sdat<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self, FormatError> {
        let index = SdatIndex::parse(data, data.len())?;
        Ok(Self { data, index })
    }

    pub const fn index(&self) -> &SdatIndex {
        &self.index
    }

    pub fn into_index(self) -> SdatIndex {
        self.index
    }

    pub fn fat(&self) -> &[SdatFatEntry] {
        self.index.fat()
    }

    pub fn sequences(&self) -> &[Option<SeqInfo>] {
        self.index.sequences()
    }

    pub fn banks(&self) -> &[Option<BankInfo>] {
        self.index.banks()
    }

    pub fn wave_archives(&self) -> &[Option<WaveArcInfo>] {
        self.index.wave_archives()
    }

    pub fn streams(&self) -> &[Option<StrmInfo>] {
        self.index.streams()
    }

    pub fn sequence_symbols(&self) -> &[Option<String>] {
        self.index.sequence_symbols()
    }

    pub fn file_data(&self, file_id: u16) -> Result<&'a [u8], FormatError> {
        let range = self.index.file_range(file_id)?;
        let (start, size) = (range.start, range.len());
        self.data.get(range).ok_or(FormatError::InvalidBlock {
            format: "SDAT_FILE",
            offset: start,
            size,
        })
    }
}

fn record_table<'a>(
    block: &'a [u8],
    count_offset: usize,
    format: &'static str,
    max: usize,
) -> Result<&'a [[u8; 4]], FormatError> {
    let count = read_u32_le(block, count_offset)? as usize;
    if count > max {
        return Err(FormatError::TooManyRecords {
            table: format,
            count,
            max,
        });
    }
    let start = count_offset + 4;
    let end = start + count * 4;
    let table = block.get(start..end).ok_or(FormatError::Truncated {
        expected: end,
        actual: block.len(),
    })?;
    Ok(table.as_chunks().0)
}
