use alloc::string::String;

use crate::crc16::nds_crc16;
use crate::error::{NdsError, read_u16_le, slice_range};

pub const BANNER_V1_SIZE: usize = 0x840;
const TITLE_OFFSET: usize = 0x240;
const TITLE_STRIDE: usize = 0x100;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Banner {
    pub version: u16,
    pub crc16_v1: u16,
    pub titles: [String; 6],
}

impl Banner {
    pub fn parse(rom: &[u8], offset: u32) -> Result<Self, NdsError> {
        let block = slice_range(rom, "banner", offset as usize, BANNER_V1_SIZE)?;
        let version = read_u16_le(block, 0)?;
        if version == 0 {
            return Err(NdsError::UnsupportedBannerVersion(version));
        }
        let crc16_v1 = read_u16_le(block, 2)?;
        let actual = nds_crc16(&block[0x020..BANNER_V1_SIZE]);
        if actual != crc16_v1 {
            return Err(NdsError::InvalidBannerCrc {
                expected: crc16_v1,
                actual,
            });
        }
        let titles = [
            decode_utf16_title(block, 0),
            decode_utf16_title(block, 1),
            decode_utf16_title(block, 2),
            decode_utf16_title(block, 3),
            decode_utf16_title(block, 4),
            decode_utf16_title(block, 5),
        ];
        Ok(Self {
            version,
            crc16_v1,
            titles,
        })
    }
}

fn decode_utf16_title(block: &[u8], index: usize) -> String {
    let start = TITLE_OFFSET + index * TITLE_STRIDE;
    let slice = &block[start..start + TITLE_STRIDE];
    let mut units = [0u16; TITLE_STRIDE / 2];
    let mut count = 0;
    for &chunk in slice.as_chunks::<2>().0 {
        let unit = u16::from_le_bytes(chunk);
        if unit == 0 {
            break;
        }
        units[count] = unit;
        count += 1;
    }
    String::from_utf16_lossy(&units[..count])
}
