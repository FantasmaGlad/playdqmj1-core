mod argument;
mod command;
mod fault;
mod script;

pub use argument::{Argument, LONGEST_LENGTH};
pub use command::{Command, Control, Instruction, Operation};
pub use fault::SequenceError;
pub use script::Script;

use alloc::vec::Vec;

use crate::audio::{DATA_MAGIC, FileLen, data_file, word};
use crate::error::{FormatError, read_u32_le};
use crate::nitro::{NITRO_HEADER_LEN, NitroHeader};

pub const SSEQ_MAGIC: [u8; 4] = *b"SSEQ";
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

    pub fn encoded_len(&self) -> Result<usize, FormatError> {
        self.file_len().map(FileLen::get)
    }

    fn file_len(&self) -> Result<FileLen, FormatError> {
        FileLen::new("SSEQ", BYTECODE_AT.saturating_add(self.bytecode.len()))
    }

    pub fn to_bytes(&self) -> Result<Vec<u8>, FormatError> {
        let mut out = data_file(SSEQ_MAGIC, self.version, "SSEQ", self.file_len()?)?;
        out.extend(word("SSEQ", BYTECODE_AT)?);
        out.extend(self.bytecode);
        Ok(out)
    }
}
