use alloc::vec::Vec;

use crate::error::{FormatError, read_u32_le};

pub const MAX_SCENERY_NAMES: usize = 512;
pub const SCENERY_NAME_LEN: usize = 8;

const TABLE: &str = "scenery names";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CodeImage<'a> {
    pub address: u32,
    pub bytes: &'a [u8],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Scenery<'a> {
    pub day: &'a str,
    pub night: &'a str,
}

impl<'a> CodeImage<'a> {
    pub fn scenery_names(&self, table: u32, count: usize) -> Result<Vec<&'a str>, FormatError> {
        if count > MAX_SCENERY_NAMES {
            return Err(FormatError::TooManyRecords {
                table: TABLE,
                count,
                max: MAX_SCENERY_NAMES,
            });
        }
        let pointers = self.after(table, 0)?;
        (0..count)
            .map(|record| {
                let name = self.after(read_u32_le(pointers, record * 4)?, record)?;
                let end = name.iter().take(SCENERY_NAME_LEN).position(|&b| b == 0);
                end.and_then(|end| core::str::from_utf8(&name[..end]).ok())
                    .filter(|name| {
                        !name.is_empty() && name.bytes().all(|byte| byte.is_ascii_graphic())
                    })
                    .ok_or(FormatError::InvalidName {
                        table: TABLE,
                        record,
                    })
            })
            .collect()
    }

    pub fn sceneries(&self, table: u32, count: usize) -> Result<Vec<Scenery<'a>>, FormatError> {
        let names = self.scenery_names(table, count.saturating_mul(2))?;
        let pairs = names.as_chunks::<2>().0.iter();
        Ok(pairs.map(|&[day, night]| Scenery { day, night }).collect())
    }

    fn after(&self, address: u32, record: usize) -> Result<&'a [u8], FormatError> {
        let offset = address.checked_sub(self.address);
        offset
            .and_then(|offset| self.bytes.get(usize::try_from(offset).ok()?..))
            .ok_or(FormatError::InvalidPointer {
                table: TABLE,
                record,
                address,
            })
    }
}
