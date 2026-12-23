use alloc::vec::Vec;

use super::fault::SequenceError;
use crate::error::{FormatError, read_u16_le};

pub const LONGEST_LENGTH: i32 = 0x0FFF_FFFF;
const LENGTH_BYTES: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Argument {
    Value(i32),
    Random { low: i16, high: i16 },
    Variable(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Encoding {
    Byte,
    SignedByte,
    Word,
    SignedWord,
    Length,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Prefix {
    None,
    Random,
    Variable,
}

#[derive(Debug)]
pub(super) struct Reader<'a> {
    bytes: &'a [u8],
    pub at: usize,
}

impl<'a> Reader<'a> {
    pub const fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, at: 0 }
    }

    pub fn byte(&mut self) -> Result<u8, FormatError> {
        let byte = self.bytes.get(self.at).copied();
        self.at += 1;
        byte.ok_or(FormatError::Truncated {
            expected: self.at,
            actual: self.bytes.len(),
        })
    }

    pub fn word(&mut self) -> Result<u16, FormatError> {
        let word = read_u16_le(self.bytes, self.at)?;
        self.at += 2;
        Ok(word)
    }

    pub fn address(&mut self) -> Result<u32, FormatError> {
        let low = u32::from(self.word()?);
        Ok(low | u32::from(self.byte()?) << 16)
    }

    fn length(&mut self, code: u8) -> Result<i32, FormatError> {
        let mut value = 0;
        for rank in 0..LENGTH_BYTES {
            let byte = self.byte()?;
            value = value << 7 | i32::from(byte & 0x7F);
            let ends = byte & 0x80 == 0;
            if rank == 0 && value == 0 && !ends {
                break;
            }
            if ends {
                return Ok(value);
            }
        }
        Err(SequenceError::LongLength { code }.into())
    }

    pub fn argument(
        &mut self,
        code: u8,
        encoding: Encoding,
        prefix: Prefix,
    ) -> Result<Argument, FormatError> {
        Ok(match prefix {
            Prefix::Random => Argument::Random {
                low: self.word()?.cast_signed(),
                high: self.word()?.cast_signed(),
            },
            Prefix::Variable => Argument::Variable(self.byte()?),
            Prefix::None => Argument::Value(match encoding {
                Encoding::Byte => i32::from(self.byte()?),
                Encoding::SignedByte => i32::from(self.byte()?.cast_signed()),
                Encoding::Word => i32::from(self.word()?),
                Encoding::SignedWord => i32::from(self.word()?.cast_signed()),
                Encoding::Length => self.length(code)?,
            }),
        })
    }
}

impl Encoding {
    fn write(self, value: i32, out: &mut Vec<u8>) -> Option<()> {
        match self {
            Self::Byte => out.push(u8::try_from(value).ok()?),
            Self::SignedByte => out.push(i8::try_from(value).ok()?.cast_unsigned()),
            Self::Word => out.extend(u16::try_from(value).ok()?.to_le_bytes()),
            Self::SignedWord => out.extend(i16::try_from(value).ok()?.to_le_bytes()),
            Self::Length => write_length(value, out)?,
        }
        Some(())
    }
}

fn write_length(value: i32, out: &mut Vec<u8>) -> Option<()> {
    if !(0..=LONGEST_LENGTH).contains(&value) {
        return None;
    }
    let left = |group: usize| value.cast_unsigned() >> (group * 7);
    for group in (0..LENGTH_BYTES).rev() {
        if group == 0 || left(group) != 0 {
            let [low, ..] = left(group).to_le_bytes();
            out.push(if group == 0 { low & 0x7F } else { low | 0x80 });
        }
    }
    Some(())
}

impl Argument {
    pub(super) const fn prefix(self) -> Prefix {
        match self {
            Self::Value(_) => Prefix::None,
            Self::Random { .. } => Prefix::Random,
            Self::Variable(_) => Prefix::Variable,
        }
    }

    pub(super) fn write(
        self,
        code: u8,
        encoding: Encoding,
        out: &mut Vec<u8>,
    ) -> Result<(), FormatError> {
        match self {
            Self::Value(value) => {
                encoding
                    .write(value, out)
                    .ok_or(SequenceError::InvalidArgument {
                        code,
                        value: i64::from(value),
                    })?
            }
            Self::Random { low, high } => {
                out.extend(low.to_le_bytes());
                out.extend(high.to_le_bytes());
            }
            Self::Variable(variable) => out.push(variable),
        }
        Ok(())
    }
}
