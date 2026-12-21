use crate::audio::DATA_MAGIC;
use crate::error::{FormatError, read_u32_le};
use crate::nitro::NitroHeader;

pub const SSEQ_MAGIC: [u8; 4] = *b"SSEQ";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sseq<'a> {
    pub version: u16,
    bytecode: &'a [u8],
}

impl<'a> Sseq<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self, FormatError> {
        let header = NitroHeader::parse(data, SSEQ_MAGIC, 28)?;
        let header_size = usize::from(header.header_size);
        let data_block = header.first_block(data, DATA_MAGIC, "SSEQ")?;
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
            version: header.version,
            bytecode: &data[base_offset..end],
        })
    }

    pub fn bytecode(&self) -> &'a [u8] {
        self.bytecode
    }
}
