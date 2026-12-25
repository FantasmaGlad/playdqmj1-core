pub mod index;
pub mod sbnk;
pub mod song;
pub mod sseq;
pub mod swar;
pub mod wave;

pub use index::SdatIndex;
pub use song::{NamedFile, SongArchive};

use alloc::string::String;
use alloc::vec::Vec;

use crate::error::{FormatError, read_u32_le};
use crate::nitro::{NITRO_HEADER_LEN, NitroHeader};

pub const SDAT_MAGIC: [u8; 4] = *b"SDAT";
pub const SYMB_MAGIC: [u8; 4] = *b"SYMB";
pub const INFO_MAGIC: [u8; 4] = *b"INFO";
pub const FAT_MAGIC: [u8; 4] = *b"FAT ";
pub const DATA_MAGIC: [u8; 4] = *b"DATA";
pub const FILE_MAGIC: [u8; 4] = *b"FILE";
pub const MAX_SDAT_RECORDS: usize = 8_192;
pub const LARGEST_CARD: u32 = 512 << 20;
pub const WAVE_ARCHIVES: usize = 4;
pub const SDAT_HEADER_LEN: usize = 0x40;
const DATA_COUNT_OFFSET: usize = 40;
const TABLE_START: usize = NITRO_HEADER_LEN + DATA_COUNT_OFFSET + 4;
const DATA_HEADER_SIZE: u16 = 16;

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
    pub wave_archives: [u16; WAVE_ARCHIVES],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WaveArcInfo {
    pub file_id: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlayerInfo {
    pub sequences: u16,
    pub voices: u16,
    pub heap: u32,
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

    pub fn players(&self) -> Result<&[Option<PlayerInfo>], FormatError> {
        self.index.players()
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
    check_count(format, count, max)?;
    let start = count_offset + 4;
    let end = start + count * 4;
    let table = block.get(start..end).ok_or(FormatError::Truncated {
        expected: end,
        actual: block.len(),
    })?;
    Ok(table.as_chunks().0)
}

fn word(format: &'static str, value: usize) -> Result<[u8; 4], FormatError> {
    FileLen::new(format, value).map(|len| len.0.to_le_bytes())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct FileLen(u32);

impl FileLen {
    fn new(format: &'static str, len: usize) -> Result<Self, FormatError> {
        u32::try_from(len)
            .ok()
            .filter(|&len| len <= LARGEST_CARD)
            .map(Self)
            .ok_or(FormatError::InvalidField {
                table: format,
                record: 0,
                field: "size",
                value: len,
                max: LARGEST_CARD as usize,
            })
    }

    const fn get(self) -> usize {
        self.0 as usize
    }

    fn open(self, magic: [u8; 4], version: u16, header_size: u16, block_count: u16) -> Vec<u8> {
        let header = NitroHeader {
            magic,
            version,
            file_size: self.0,
            header_size,
            block_count,
        };
        let mut out = Vec::with_capacity(self.get());
        out.extend(header.to_bytes());
        out
    }
}

const fn check_count(table: &'static str, count: usize, max: usize) -> Result<(), FormatError> {
    if count > max {
        return Err(FormatError::TooManyRecords { table, count, max });
    }
    Ok(())
}

fn data_file(
    magic: [u8; 4],
    version: u16,
    format: &'static str,
    len: FileLen,
) -> Result<Vec<u8>, FormatError> {
    let mut out = len.open(magic, version, DATA_HEADER_SIZE, 1);
    out.extend(DATA_MAGIC);
    out.extend(word(format, len.get() - NITRO_HEADER_LEN)?);
    Ok(out)
}

fn table_file(
    magic: [u8; 4],
    version: u16,
    format: &'static str,
    table: &[[u8; 4]],
    len: FileLen,
) -> Result<Vec<u8>, FormatError> {
    let count = word(format, table.len())?;
    let mut out = data_file(magic, version, format, len)?;
    out.resize(NITRO_HEADER_LEN + DATA_COUNT_OFFSET, 0);
    out.extend(count);
    out.extend(table.as_flattened());
    Ok(out)
}
