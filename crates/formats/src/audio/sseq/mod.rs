mod argument;
mod command;
mod fault;
mod script;

pub use argument::{Argument, LONGEST_LENGTH};
pub use command::{Command, Control, Instruction, Operation};
pub use fault::SequenceError;
pub use script::Script;

use alloc::vec::Vec;

use crate::audio::DATA_MAGIC;
use crate::error::{FormatError, read_u32_le};
use crate::nitro::{NITRO_BOM, NITRO_HEADER_LEN, NitroHeader};

pub const SSEQ_MAGIC: [u8; 4] = *b"SSEQ";
const HEADER_SIZE: u16 = 16;
const BLOCK_COUNT: u16 = 1;
const BYTECODE_AT: usize = NITRO_HEADER_LEN + 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sseq<'a> {
    pub version: u16,
    bytecode: &'a [u8],
}

impl<'a> Sseq<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self, FormatError> {
        let header = NitroHeader::parse(data, SSEQ_MAGIC, BYTECODE_AT)?;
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

    pub const fn new(version: u16, bytecode: &'a [u8]) -> Self {
        Self { version, bytecode }
    }

    pub fn bytecode(&self) -> &'a [u8] {
        self.bytecode
    }

    pub fn to_bytes(&self) -> Result<Vec<u8>, FormatError> {
        let total = BYTECODE_AT + self.bytecode.len();
        let word = |value: usize| {
            u32::try_from(value)
                .map(u32::to_le_bytes)
                .map_err(|_| FormatError::InvalidBlock {
                    format: "SSEQ",
                    offset: BYTECODE_AT,
                    size: self.bytecode.len(),
                })
        };
        let mut out = Vec::with_capacity(total);
        out.extend(SSEQ_MAGIC);
        out.extend(NITRO_BOM.to_le_bytes());
        out.extend(self.version.to_le_bytes());
        out.extend(word(total)?);
        out.extend(HEADER_SIZE.to_le_bytes());
        out.extend(BLOCK_COUNT.to_le_bytes());
        out.extend(DATA_MAGIC);
        out.extend(word(total - NITRO_HEADER_LEN)?);
        out.extend(word(BYTECODE_AT)?);
        out.extend(self.bytecode);
        Ok(out)
    }
}
