use crate::error::{FormatError, check_magic, read_u16_le, read_u32_le};

pub const SSEQ_MAGIC: [u8; 4] = *b"SSEQ";
pub const DATA_MAGIC: [u8; 4] = *b"DATA";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sseq<'a> {
    pub version: u16,
    bytecode: &'a [u8],
}

impl<'a> Sseq<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self, FormatError> {
        check_magic(data, SSEQ_MAGIC)?;
        if data.len() < 28 {
            return Err(FormatError::Truncated {
                expected: 28,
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
            format: "SSEQ",
            offset: header_size,
            size: 0,
        })?;
        check_magic(data_block, DATA_MAGIC)?;
        let block_size = read_u32_le(data_block, 4)? as usize;
        let base_offset = read_u32_le(data_block, 8)? as usize;
        let end = header_size
            .checked_add(block_size)
            .ok_or(FormatError::InvalidBlock {
                format: "SSEQ",
                offset: header_size,
                size: block_size,
            })?;
        if base_offset > end || end > data.len() {
            return Err(FormatError::InvalidBlock {
                format: "SSEQ",
                offset: base_offset,
                size: block_size,
            });
        }
        Ok(Self {
            version,
            bytecode: &data[base_offset..end],
        })
    }

    pub fn bytecode(&self) -> &'a [u8] {
        self.bytecode
    }
}
