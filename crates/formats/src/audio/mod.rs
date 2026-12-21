pub mod sbnk;
pub mod sseq;
pub mod swar;

use alloc::vec::Vec;

use crate::error::{FormatError, check_magic, read_u16_le, read_u32_le};

pub const SDAT_MAGIC: [u8; 4] = *b"SDAT";
pub const SYMB_MAGIC: [u8; 4] = *b"SYMB";
pub const INFO_MAGIC: [u8; 4] = *b"INFO";
pub const FAT_MAGIC: [u8; 4] = *b"FAT ";
pub const MAX_SDAT_RECORDS: usize = 8_192;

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
    fat: Vec<SdatFatEntry>,
    sequences: Vec<Option<SeqInfo>>,
    banks: Vec<Option<BankInfo>>,
    wave_archives: Vec<Option<WaveArcInfo>>,
    streams: Vec<Option<StrmInfo>>,
}

impl<'a> Sdat<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self, FormatError> {
        check_magic(data, SDAT_MAGIC)?;
        if data.len() < 0x40 {
            return Err(FormatError::Truncated {
                expected: 0x40,
                actual: data.len(),
            });
        }
        let bom = read_u16_le(data, 4)?;
        if bom != 0xFEFF {
            return Err(FormatError::InvalidBom(bom));
        }
        let info_off = read_u32_le(data, 0x18)? as usize;
        let info_size = read_u32_le(data, 0x1C)? as usize;
        let fat_off = read_u32_le(data, 0x20)? as usize;
        let fat_size = read_u32_le(data, 0x24)? as usize;

        let info = slice_block(data, "INFO", info_off, info_size, INFO_MAGIC)?;
        let fat_block = slice_block(data, "FAT", fat_off, fat_size, FAT_MAGIC)?;
        let fat = parse_sdat_fat(data, fat_block)?;

        let sequences = parse_info_list(info, read_u32_le(info, 8)? as usize, |rec| {
            Ok(SeqInfo {
                file_id: read_u16_le(rec, 0)?,
                bank_id: read_u16_le(rec, 4)?,
                volume: *rec.get(6).ok_or(FormatError::Truncated {
                    expected: 7,
                    actual: rec.len(),
                })?,
                channel_priority: *rec.get(7).ok_or(FormatError::Truncated {
                    expected: 8,
                    actual: rec.len(),
                })?,
                player_priority: *rec.get(8).ok_or(FormatError::Truncated {
                    expected: 9,
                    actual: rec.len(),
                })?,
                player_id: *rec.get(9).ok_or(FormatError::Truncated {
                    expected: 10,
                    actual: rec.len(),
                })?,
            })
        })?;
        let banks = parse_info_list(info, read_u32_le(info, 16)? as usize, |rec| {
            Ok(BankInfo {
                file_id: read_u16_le(rec, 0)?,
                wave_archives: [
                    read_u16_le(rec, 4)?,
                    read_u16_le(rec, 6)?,
                    read_u16_le(rec, 8)?,
                    read_u16_le(rec, 10)?,
                ],
            })
        })?;
        let wave_archives = parse_info_list(info, read_u32_le(info, 20)? as usize, |rec| {
            Ok(WaveArcInfo {
                file_id: read_u16_le(rec, 0)?,
            })
        })?;
        let streams = parse_info_list(info, read_u32_le(info, 36)? as usize, |rec| {
            Ok(StrmInfo {
                file_id: read_u16_le(rec, 0)?,
                volume: *rec.get(4).ok_or(FormatError::Truncated {
                    expected: 5,
                    actual: rec.len(),
                })?,
                priority: *rec.get(5).ok_or(FormatError::Truncated {
                    expected: 6,
                    actual: rec.len(),
                })?,
                player_id: *rec.get(6).ok_or(FormatError::Truncated {
                    expected: 7,
                    actual: rec.len(),
                })?,
            })
        })?;

        Ok(Self {
            data,
            fat,
            sequences,
            banks,
            wave_archives,
            streams,
        })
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

    pub fn streams(&self) -> &[Option<StrmInfo>] {
        &self.streams
    }

    pub fn sequence_symbols(&self) -> Result<Vec<Option<&'a str>>, FormatError> {
        let symb_off = read_u32_le(self.data, 0x10)? as usize;
        let symb_size = read_u32_le(self.data, 0x14)? as usize;
        if symb_off == 0 || symb_size == 0 {
            return Ok(Vec::new());
        }
        let symb = slice_block(self.data, "SYMB", symb_off, symb_size, SYMB_MAGIC)?;
        let list_off = read_u32_le(symb, 8)? as usize;
        if list_off == 0 {
            return Ok(Vec::new());
        }
        let count = read_u32_le(symb, list_off)? as usize;
        if count > MAX_SDAT_RECORDS {
            return Err(FormatError::TooManyRecords {
                table: "SDAT_SYMB",
                count,
                max: MAX_SDAT_RECORDS,
            });
        }
        (0..count)
            .map(|idx| {
                let name_off = read_u32_le(symb, list_off + 4 + idx * 4)? as usize;
                if name_off == 0 {
                    return Ok(None);
                }
                symbol_at(symb, name_off).map(Some)
            })
            .collect()
    }

    pub fn file_data(&self, file_id: u16) -> Result<&'a [u8], FormatError> {
        let entry = self
            .fat
            .get(usize::from(file_id))
            .ok_or(FormatError::InvalidBlock {
                format: "SDAT_FILE",
                offset: usize::from(file_id),
                size: 0,
            })?;
        let start = entry.offset as usize;
        let size = entry.size as usize;
        let end = start.checked_add(size).ok_or(FormatError::InvalidBlock {
            format: "SDAT_FILE",
            offset: start,
            size,
        })?;
        self.data.get(start..end).ok_or(FormatError::InvalidBlock {
            format: "SDAT_FILE",
            offset: start,
            size,
        })
    }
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

fn parse_sdat_fat(full: &[u8], fat_block: &[u8]) -> Result<Vec<SdatFatEntry>, FormatError> {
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
        if end > full.len() {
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

fn parse_info_list<T, F>(
    info: &[u8],
    rel_offset: usize,
    decode: F,
) -> Result<Vec<Option<T>>, FormatError>
where
    F: Fn(&[u8]) -> Result<T, FormatError>,
{
    if rel_offset == 0 {
        return Ok(Vec::new());
    }
    let count = read_u32_le(info, rel_offset)? as usize;
    if count > MAX_SDAT_RECORDS {
        return Err(FormatError::TooManyRecords {
            table: "SDAT_INFO",
            count,
            max: MAX_SDAT_RECORDS,
        });
    }
    let mut items = Vec::with_capacity(count);
    for idx in 0..count {
        let entry_rel = read_u32_le(info, rel_offset + 4 + idx * 4)? as usize;
        if entry_rel == 0 {
            items.push(None);
            continue;
        }
        let rec = info.get(entry_rel..).ok_or(FormatError::InvalidBlock {
            format: "SDAT_INFO",
            offset: entry_rel,
            size: 0,
        })?;
        items.push(Some(decode(rec)?));
    }
    Ok(items)
}
