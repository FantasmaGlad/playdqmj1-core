use alloc::vec::Vec;

use crate::error::{FormatError, check_magic, read_u16_le, read_u32_le};

pub const SBNK_MAGIC: [u8; 4] = *b"SBNK";
pub const DATA_MAGIC: [u8; 4] = *b"DATA";
pub const MAX_INSTRUMENTS: usize = 4_096;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InstrumentRecord<'a> {
    pub record_type: u8,
    pub offset: u16,
    pub data: &'a [u8],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sbnk<'a> {
    pub version: u16,
    instruments: Vec<Option<InstrumentRecord<'a>>>,
}

impl<'a> Sbnk<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self, FormatError> {
        check_magic(data, SBNK_MAGIC)?;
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
            format: "SBNK",
            offset: header_size,
            size: 0,
        })?;
        check_magic(data_block, DATA_MAGIC)?;
        let count = read_u32_le(data_block, 40)? as usize;
        if count > MAX_INSTRUMENTS {
            return Err(FormatError::TooManyRecords {
                table: "SBNK",
                count,
                max: MAX_INSTRUMENTS,
            });
        }
        let table_start = header_size + 44;
        let table_end = table_start + count * 4;
        if data.len() < table_end {
            return Err(FormatError::Truncated {
                expected: table_end,
                actual: data.len(),
            });
        }
        let mut instruments = Vec::with_capacity(count);
        for idx in 0..count {
            let entry_pos = table_start + idx * 4;
            let record_type = data[entry_pos];
            let offset = read_u16_le(data, entry_pos + 1)?;
            if record_type == 0 {
                instruments.push(None);
                continue;
            }
            let slice = data
                .get(usize::from(offset)..)
                .ok_or(FormatError::InvalidBlock {
                    format: "SBNK",
                    offset: usize::from(offset),
                    size: 0,
                })?;
            instruments.push(Some(InstrumentRecord {
                record_type,
                offset,
                data: slice,
            }));
        }
        Ok(Self {
            version,
            instruments,
        })
    }

    pub fn instruments(&self) -> &[Option<InstrumentRecord<'a>>] {
        &self.instruments
    }
}
