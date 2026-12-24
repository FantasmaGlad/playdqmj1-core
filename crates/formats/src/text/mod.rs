mod glyph;
pub mod insert;
mod section;
mod token;

use alloc::string::String;
use alloc::vec::Vec;
use core::fmt::{self, Write as _};

use crate::error::FormatError;

pub use glyph::{GLYPH_COUNT, decode_char, encode_char};
pub use insert::TextInsert;
pub use section::{MAX_SECTIONS, MessageSections};
pub(crate) use token::INSERT;
pub use token::{TEXT_END, TextCommand, TextToken, TextTokens};

pub const MAX_MESSAGES: usize = 16_384;

impl fmt::Display for TextToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Glyph(code) => match decode_char(*code) {
                Some(ch) => f.write_char(ch),
                None => write!(f, "{{{code:02x}}}"),
            },
            Self::LineBreak => f.write_char('\n'),
            Self::Insert(slot) => write!(f, "{{d0:{slot:02x}}}"),
            Self::PlayerName => f.write_str("{f5}"),
            Self::Command(command) => {
                write!(f, "{{{:02x}", command.code())?;
                for (rank, argument) in command.arguments().iter().enumerate() {
                    let separator = if rank == 0 { ":" } else { "" };
                    write!(f, "{separator}{argument:02x}")?;
                }
                f.write_char('}')
            }
        }
    }
}

pub fn decode_string(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len());
    for token in TextTokens::new(bytes) {
        let _ = match token {
            Ok(token) => write!(&mut out, "{token}"),
            Err(error) => write!(&mut out, "{{{error}}}"),
        };
    }
    out
}

pub fn encode_string(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() + 1);
    for ch in text.chars() {
        out.push(encode_char(ch)?);
    }
    out.push(TEXT_END);
    Some(out)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MessageTable<'a> {
    slices: Vec<&'a [u8]>,
}

impl<'a> MessageTable<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self, FormatError> {
        let mut slices = Vec::new();
        let mut start = 0usize;
        for (idx, &byte) in data.iter().enumerate() {
            if byte == 0xFF {
                if slices.len() >= MAX_MESSAGES {
                    return Err(FormatError::TooManyRecords {
                        table: "message_table",
                        count: slices.len() + 1,
                        max: MAX_MESSAGES,
                    });
                }
                slices.push(&data[start..idx]);
                start = idx + 1;
            }
        }
        if start < data.len() {
            if slices.len() >= MAX_MESSAGES {
                return Err(FormatError::TooManyRecords {
                    table: "message_table",
                    count: slices.len() + 1,
                    max: MAX_MESSAGES,
                });
            }
            slices.push(&data[start..]);
        }
        Ok(Self { slices })
    }

    pub fn len(&self) -> usize {
        self.slices.len()
    }

    pub fn is_empty(&self) -> bool {
        self.slices.is_empty()
    }

    pub fn raw(&self, index: usize) -> Option<&'a [u8]> {
        self.slices.get(index).copied()
    }

    pub fn tokens(&self, index: usize) -> Option<TextTokens<'a>> {
        self.raw(index).map(TextTokens::new)
    }

    pub fn decode(&self, index: usize) -> Option<String> {
        self.raw(index).map(decode_string)
    }
}
