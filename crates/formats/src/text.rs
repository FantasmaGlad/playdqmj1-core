use alloc::string::String;
use alloc::vec::Vec;

use crate::error::FormatError;

pub const MAX_MESSAGES: usize = 16_384;

const FIRST_GLYPHS: [char; 0x6C] = [
    '0', '1', '2', '3', '4', '5', '6', '7', '8', '9', ' ', 'A', 'B', 'C', 'D', 'E', 'F', 'G', 'H',
    'I', 'J', 'K', 'L', 'M', 'N', 'O', 'P', 'Q', 'R', 'S', 'T', 'U', 'V', 'W', 'X', 'Y', 'Z', 'a',
    'b', 'c', 'd', 'e', 'f', 'g', 'h', 'i', 'j', 'k', 'l', 'm', 'n', 'o', 'p', 'q', 'r', 's', 't',
    'u', 'v', 'w', 'x', 'y', 'z', 'À', 'Á', 'Â', 'Ä', 'Ç', 'È', 'É', 'Ê', 'Ë', 'Ì', 'Í', 'Î', 'Ï',
    'Ñ', 'Ò', 'Ó', 'Ô', 'Ö', 'Ù', 'Ú', 'Û', 'Ü', 'ß', 'à', 'á', 'â', 'ä', 'ç', 'è', 'é', 'ê', 'ë',
    'ì', 'í', 'î', 'ï', 'ñ', 'ò', 'ó', 'ô', 'ö', 'ù', 'ú', 'û', 'ü',
];

const GLYPH_RUNS: [(u8, &[char]); 5] = [
    (0x00, &FIRST_GLYPHS),
    (0x9B, &['\'']),
    (0xAC, &['.']),
    (0xCC, &['-', '!']),
    (0xFE, &['\n']),
];

pub fn decode_char(byte: u8) -> Option<char> {
    GLYPH_RUNS.iter().find_map(|&(first, glyphs)| {
        let index = byte.checked_sub(first)?;
        glyphs.get(usize::from(index)).copied()
    })
}

pub fn encode_char(ch: char) -> Option<u8> {
    GLYPH_RUNS.iter().find_map(|&(first, glyphs)| {
        let index = glyphs.iter().position(|&glyph| glyph == ch)?;
        u8::try_from(index).ok()?.checked_add(first)
    })
}

pub fn decode_string(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len());
    let mut idx = 0;
    while idx < bytes.len() {
        let byte = bytes[idx];
        if byte == 0xFF {
            break;
        }
        if byte == 0xD0 {
            if let Some(&arg) = bytes.get(idx + 1) {
                use core::fmt::Write as _;
                let _ = write!(&mut out, "{{d0:{arg:02x}}}");
                idx += 2;
                continue;
            }
            break;
        }
        if let Some(ch) = decode_char(byte) {
            out.push(ch);
        } else {
            use core::fmt::Write as _;
            let _ = write!(&mut out, "{{{byte:02x}}}");
        }
        idx += 1;
    }
    out
}

pub fn encode_string(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() + 1);
    for ch in text.chars() {
        out.push(encode_char(ch)?);
    }
    out.push(0xFF);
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

    pub fn decode(&self, index: usize) -> Option<String> {
        self.raw(index).map(decode_string)
    }
}
