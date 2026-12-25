use crate::error::{FormatError, check_magic, read_u16_le, read_u32_le};

pub const NITRO_BOM: u16 = 0xFEFF;
pub const NITRO_HEADER_LEN: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NitroHeader {
    pub magic: [u8; 4],
    pub version: u16,
    pub file_size: u32,
    pub header_size: u16,
    pub block_count: u16,
}

impl NitroHeader {
    pub fn parse(data: &[u8], magic: [u8; 4], min_len: usize) -> Result<Self, FormatError> {
        check_magic(data, magic)?;
        let expected = min_len.max(NITRO_HEADER_LEN);
        if data.len() < expected {
            return Err(FormatError::Truncated {
                expected,
                actual: data.len(),
            });
        }
        let bom = read_u16_le(data, 4)?;
        if bom != NITRO_BOM {
            return Err(FormatError::InvalidBom(bom));
        }
        Ok(Self {
            magic,
            version: read_u16_le(data, 6)?,
            file_size: read_u32_le(data, 8)?,
            header_size: read_u16_le(data, 12)?,
            block_count: read_u16_le(data, 14)?,
        })
    }

    pub(crate) fn to_bytes(self) -> [u8; NITRO_HEADER_LEN] {
        let mut out = [0; NITRO_HEADER_LEN];
        out[..4].copy_from_slice(&self.magic);
        out[4..6].copy_from_slice(&NITRO_BOM.to_le_bytes());
        out[6..8].copy_from_slice(&self.version.to_le_bytes());
        out[8..12].copy_from_slice(&self.file_size.to_le_bytes());
        out[12..14].copy_from_slice(&self.header_size.to_le_bytes());
        out[14..].copy_from_slice(&self.block_count.to_le_bytes());
        out
    }

    pub(crate) fn first_block<'a>(
        &self,
        data: &'a [u8],
        magic: [u8; 4],
        format: &'static str,
    ) -> Result<&'a [u8], FormatError> {
        let offset = usize::from(self.header_size);
        let block = data.get(offset..).ok_or(FormatError::InvalidBlock {
            format,
            offset,
            size: 0,
        })?;
        check_magic(block, magic)?;
        Ok(block)
    }
}
