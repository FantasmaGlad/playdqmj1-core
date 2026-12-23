pub mod ai;
pub mod encounter;
pub mod growth;
pub mod item;
pub mod master;
pub mod monster;
pub mod pattern;
pub mod skill;
pub mod synthesis;

use crate::error::{FormatError, check_magic, read_u32_le};

pub const MAX_TABLE_RECORDS: usize = 16_384;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MagicTable<'a, const STRIDE: usize> {
    count: usize,
    payload: &'a [u8],
}

impl<'a, const STRIDE: usize> MagicTable<'a, STRIDE> {
    pub fn parse(data: &'a [u8], magic: [u8; 4], table: &'static str) -> Result<Self, FormatError> {
        check_magic(data, magic)?;
        let count = read_u32_le(data, 4)? as usize;
        if count > MAX_TABLE_RECORDS {
            return Err(FormatError::TooManyRecords {
                table,
                count,
                max: MAX_TABLE_RECORDS,
            });
        }
        let payload = data.get(8..).ok_or(FormatError::Truncated {
            expected: 8,
            actual: data.len(),
        })?;
        let expected_bytes = count
            .checked_mul(STRIDE)
            .ok_or(FormatError::TooManyRecords {
                table,
                count,
                max: MAX_TABLE_RECORDS,
            })?;
        if payload.len() != expected_bytes {
            return Err(FormatError::InvalidLength {
                table,
                expected: 8 + expected_bytes,
                actual: data.len(),
            });
        }
        Ok(Self { count, payload })
    }

    pub fn len(&self) -> usize {
        self.count
    }

    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    pub fn record(&self, index: usize) -> Option<&'a [u8]> {
        let start = index.checked_mul(STRIDE)?;
        let end = start.checked_add(STRIDE)?;
        self.payload.get(start..end)
    }

    pub fn iter(&self) -> impl Iterator<Item = &'a [u8]> + use<'a, STRIDE> {
        self.payload
            .as_chunks::<STRIDE>()
            .0
            .iter()
            .map(<[u8; STRIDE]>::as_slice)
    }
}
