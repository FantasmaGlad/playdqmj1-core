use alloc::string::String;
use alloc::vec::Vec;
use core::ops::Range;

use crate::audio::{
    BankInfo, FAT_MAGIC, INFO_MAGIC, MAX_SDAT_RECORDS, PlayerInfo, SDAT_HEADER_LEN, SDAT_MAGIC,
    SYMB_MAGIC, SdatFatEntry, SeqInfo, StrmInfo, WaveArcInfo, record_table,
};
use crate::error::{FormatError, check_magic, read_u16_le, read_u32_le};
use crate::nitro::NitroHeader;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SdatIndex {
    total_len: usize,
    fat: Vec<SdatFatEntry>,
    sequences: Vec<Option<SeqInfo>>,
    banks: Vec<Option<BankInfo>>,
    wave_archives: Vec<Option<WaveArcInfo>>,
    players: Result<Vec<Option<PlayerInfo>>, FormatError>,
    streams: Vec<Option<StrmInfo>>,
    sequence_symbols: Vec<Option<String>>,
}

impl SdatIndex {
    pub fn head_len(header: &[u8]) -> Result<usize, FormatError> {
        NitroHeader::parse(header, SDAT_MAGIC, SDAT_HEADER_LEN)?;
        [0x10, 0x18, 0x20]
            .iter()
            .try_fold(SDAT_HEADER_LEN, |acc, &pointer| {
                let offset = read_u32_le(header, pointer)? as usize;
                let size = read_u32_le(header, pointer + 4)? as usize;
                let end = offset.checked_add(size).ok_or(FormatError::InvalidBlock {
                    format: "SDAT",
                    offset,
                    size,
                })?;
                Ok(acc.max(end))
            })
    }

    pub fn parse(data: &[u8], total_len: usize) -> Result<Self, FormatError> {
        NitroHeader::parse(data, SDAT_MAGIC, SDAT_HEADER_LEN)?;
        let info_off = read_u32_le(data, 0x18)? as usize;
        let info_size = read_u32_le(data, 0x1C)? as usize;
        let fat_off = read_u32_le(data, 0x20)? as usize;
        let fat_size = read_u32_le(data, 0x24)? as usize;

        let info = slice_block(data, "INFO", info_off, info_size, INFO_MAGIC)?;
        let fat_block = slice_block(data, "FAT", fat_off, fat_size, FAT_MAGIC)?;
        let fat = parse_sdat_fat(total_len, fat_block)?;
        let sequence_symbols = parse_sequence_symbols(data)?;

        let sequences = parse_info_list(info, read_u32_le(info, 8)? as usize, decode_sequence)?;
        let banks = parse_info_list(info, read_u32_le(info, 16)? as usize, decode_bank)?;
        let wave_archives = parse_info_list(info, read_u32_le(info, 20)? as usize, |rec| {
            Ok(WaveArcInfo {
                file_id: read_u16_le(rec, 0)?,
            })
        })?;
        let players = read_u32_le(info, 24)
            .and_then(|list| parse_info_list(info, list as usize, decode_player));
        let streams = parse_info_list(info, read_u32_le(info, 36)? as usize, decode_stream)?;

        Ok(Self {
            total_len,
            fat,
            sequences,
            banks,
            wave_archives,
            players,
            streams,
            sequence_symbols,
        })
    }

    pub const fn total_len(&self) -> usize {
        self.total_len
    }

    pub fn fat(&self) -> &[SdatFatEntry] {
        &self.fat
    }

    pub fn sequences(&self) -> &[Option<SeqInfo>] {
        &self.sequences
    }

    pub fn banks(&self) -> &[Option<BankInfo>] {
        &self.banks
    }

    pub fn wave_archives(&self) -> &[Option<WaveArcInfo>] {
        &self.wave_archives
    }

    pub fn players(&self) -> Result<&[Option<PlayerInfo>], FormatError> {
        self.players.as_deref().map_err(Clone::clone)
    }

    pub fn streams(&self) -> &[Option<StrmInfo>] {
        &self.streams
    }

    pub fn sequence_symbols(&self) -> &[Option<String>] {
        &self.sequence_symbols
    }

    pub fn file_range(&self, file_id: u16) -> Result<Range<usize>, FormatError> {
        let entry = self
            .fat
            .get(usize::from(file_id))
            .ok_or(FormatError::InvalidBlock {
                format: "SDAT_FILE",
                offset: usize::from(file_id),
                size: 0,
            })?;
        let start = entry.offset as usize;
        Ok(start..start + entry.size as usize)
    }
}

fn byte(rec: &[u8], offset: usize) -> Result<u8, FormatError> {
    rec.get(offset).copied().ok_or(FormatError::Truncated {
        expected: offset + 1,
        actual: rec.len(),
    })
}

fn decode_sequence(rec: &[u8]) -> Result<SeqInfo, FormatError> {
    Ok(SeqInfo {
        file_id: read_u16_le(rec, 0)?,
        bank_id: read_u16_le(rec, 4)?,
        volume: byte(rec, 6)?,
        channel_priority: byte(rec, 7)?,
        player_priority: byte(rec, 8)?,
        player_id: byte(rec, 9)?,
    })
}

fn decode_bank(rec: &[u8]) -> Result<BankInfo, FormatError> {
    Ok(BankInfo {
        file_id: read_u16_le(rec, 0)?,
        wave_archives: [
            read_u16_le(rec, 4)?,
            read_u16_le(rec, 6)?,
            read_u16_le(rec, 8)?,
            read_u16_le(rec, 10)?,
        ],
    })
}

fn decode_player(rec: &[u8]) -> Result<PlayerInfo, FormatError> {
    Ok(PlayerInfo {
        sequences: read_u16_le(rec, 0)?,
        voices: read_u16_le(rec, 2)?,
        heap: read_u32_le(rec, 4)?,
    })
}

fn decode_stream(rec: &[u8]) -> Result<StrmInfo, FormatError> {
    Ok(StrmInfo {
        file_id: read_u16_le(rec, 0)?,
        volume: byte(rec, 4)?,
        priority: byte(rec, 5)?,
        player_id: byte(rec, 6)?,
    })
}

fn parse_sequence_symbols(data: &[u8]) -> Result<Vec<Option<String>>, FormatError> {
    let symb_off = read_u32_le(data, 0x10)? as usize;
    let symb_size = read_u32_le(data, 0x14)? as usize;
    if symb_off == 0 || symb_size == 0 {
        return Ok(Vec::new());
    }
    let symb = slice_block(data, "SYMB", symb_off, symb_size, SYMB_MAGIC)?;
    let list_off = read_u32_le(symb, 8)? as usize;
    if list_off == 0 {
        return Ok(Vec::new());
    }
    let mut symbols = Vec::new();
    let mut name_bytes = 0usize;
    for &entry in record_table(symb, list_off, "SDAT_SYMB", MAX_SDAT_RECORDS)? {
        let name_off = u32::from_le_bytes(entry) as usize;
        if name_off == 0 {
            symbols.push(None);
            continue;
        }
        let name = symbol_at(symb, name_off)?;
        name_bytes += name.len();
        if name_bytes > symb.len() {
            return Err(FormatError::TooManyRecords {
                table: "SDAT_SYMB_names",
                count: name_bytes,
                max: symb.len(),
            });
        }
        symbols.push(Some(String::from(name)));
    }
    Ok(symbols)
}

fn slice_block<'a>(
    data: &'a [u8],
    format: &'static str,
    offset: usize,
    size: usize,
    magic: [u8; 4],
) -> Result<&'a [u8], FormatError> {
    let end = offset.checked_add(size).ok_or(FormatError::InvalidBlock {
        format,
        offset,
        size,
    })?;
    let block = data.get(offset..end).ok_or(FormatError::InvalidBlock {
        format,
        offset,
        size,
    })?;
    check_magic(block, magic)?;
    Ok(block)
}

fn symbol_at(symb: &[u8], offset: usize) -> Result<&str, FormatError> {
    let invalid = FormatError::InvalidBlock {
        format: "SDAT_SYMB",
        offset,
        size: symb.len(),
    };
    let tail = symb.get(offset..).ok_or(invalid.clone())?;
    let len = tail.iter().position(|&b| b == 0).ok_or(invalid.clone())?;
    core::str::from_utf8(&tail[..len]).map_err(|_| invalid)
}

fn parse_sdat_fat(total_len: usize, fat_block: &[u8]) -> Result<Vec<SdatFatEntry>, FormatError> {
    let count = read_u32_le(fat_block, 8)? as usize;
    if count > MAX_SDAT_RECORDS {
        return Err(FormatError::TooManyRecords {
            table: "SDAT_FAT",
            count,
            max: MAX_SDAT_RECORDS,
        });
    }
    let table_end = 12usize
        .checked_add(count * 16)
        .ok_or(FormatError::TooManyRecords {
            table: "SDAT_FAT",
            count,
            max: MAX_SDAT_RECORDS,
        })?;
    if fat_block.len() < table_end {
        return Err(FormatError::Truncated {
            expected: table_end,
            actual: fat_block.len(),
        });
    }
    let mut entries = Vec::with_capacity(count);
    for idx in 0..count {
        let base = 12 + idx * 16;
        let offset = read_u32_le(fat_block, base)?;
        let size = read_u32_le(fat_block, base + 4)?;
        let end =
            (offset as usize)
                .checked_add(size as usize)
                .ok_or(FormatError::InvalidBlock {
                    format: "SDAT_FAT",
                    offset: offset as usize,
                    size: size as usize,
                })?;
        if end > total_len {
            return Err(FormatError::InvalidBlock {
                format: "SDAT_FAT",
                offset: offset as usize,
                size: size as usize,
            });
        }
        entries.push(SdatFatEntry { offset, size });
    }
    Ok(entries)
}

fn parse_info_list<T>(
    info: &[u8],
    rel_offset: usize,
    decode: fn(&[u8]) -> Result<T, FormatError>,
) -> Result<Vec<Option<T>>, FormatError> {
    if rel_offset == 0 {
        return Ok(Vec::new());
    }
    record_table(info, rel_offset, "SDAT_INFO", MAX_SDAT_RECORDS)?
        .iter()
        .map(|&entry| {
            let offset = u32::from_le_bytes(entry) as usize;
            if offset == 0 {
                return Ok(None);
            }
            let record = info.get(offset..).ok_or(FormatError::InvalidBlock {
                format: "SDAT_INFO",
                offset,
                size: 0,
            })?;
            decode(record).map(Some)
        })
        .collect()
}
