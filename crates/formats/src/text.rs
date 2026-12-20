use alloc::string::String;
use alloc::vec::Vec;

use crate::error::FormatError;

pub const MAX_MESSAGES: usize = 16_384;

pub fn decode_char(byte: u8) -> Option<char> {
    match byte {
        0x00..=0x09 => Some(char::from(b'0' + byte)),
        0x0A => Some(' '),
        0x0B..=0x24 => Some(char::from(b'A' + (byte - 0x0B))),
        0x25..=0x3E => Some(char::from(b'a' + (byte - 0x25))),
        0x3F => Some('À'),
        0x40 => Some('Á'),
        0x41 => Some('Â'),
        0x42 => Some('Ä'),
        0x43 => Some('Ç'),
        0x44 => Some('È'),
        0x45 => Some('É'),
        0x46 => Some('Ê'),
        0x47 => Some('Ë'),
        0x48 => Some('Ì'),
        0x49 => Some('Í'),
        0x4A => Some('Î'),
        0x4B => Some('Ï'),
        0x4C => Some('Ñ'),
        0x4D => Some('Ò'),
        0x4E => Some('Ó'),
        0x4F => Some('Ô'),
        0x50 => Some('Ö'),
        0x51 => Some('Ù'),
        0x52 => Some('Ú'),
        0x53 => Some('Û'),
        0x54 => Some('Ü'),
        0x55 => Some('ß'),
        0x56 => Some('à'),
        0x57 => Some('á'),
        0x58 => Some('â'),
        0x59 => Some('ä'),
        0x5A => Some('ç'),
        0x5B => Some('è'),
        0x5C => Some('é'),
        0x5D => Some('ê'),
        0x5E => Some('ë'),
        0x5F => Some('ì'),
        0x60 => Some('í'),
        0x61 => Some('î'),
        0x62 => Some('ï'),
        0x63 => Some('ñ'),
        0x64 => Some('ò'),
        0x65 => Some('ó'),
        0x66 => Some('ô'),
        0x67 => Some('ö'),
        0x68 => Some('ù'),
        0x69 => Some('ú'),
        0x6A => Some('û'),
        0x6B => Some('ü'),
        0x9B => Some('\''),
        0xAC => Some('.'),
        0xCC => Some('-'),
        0xCD => Some('!'),
        0xFE => Some('\n'),
        _ => None,
    }
}

pub fn encode_char(ch: char) -> Option<u8> {
    match ch {
        '0'..='9' => Some(ch as u8 - b'0'),
        ' ' => Some(0x0A),
        'A'..='Z' => Some(0x0B + (ch as u8 - b'A')),
        'a'..='z' => Some(0x25 + (ch as u8 - b'a')),
        'À' => Some(0x3F),
        'Á' => Some(0x40),
        'Â' => Some(0x41),
        'Ä' => Some(0x42),
        'Ç' => Some(0x43),
        'È' => Some(0x44),
        'É' => Some(0x45),
        'Ê' => Some(0x46),
        'Ë' => Some(0x47),
        'Ì' => Some(0x48),
        'Í' => Some(0x49),
        'Î' => Some(0x4A),
        'Ï' => Some(0x4B),
        'Ñ' => Some(0x4C),
        'Ò' => Some(0x4D),
        'Ó' => Some(0x4E),
        'Ô' => Some(0x4F),
        'Ö' => Some(0x50),
        'Ù' => Some(0x51),
        'Ú' => Some(0x52),
        'Û' => Some(0x53),
        'Ü' => Some(0x54),
        'ß' => Some(0x55),
        'à' => Some(0x56),
        'á' => Some(0x57),
        'â' => Some(0x58),
        'ä' => Some(0x59),
        'ç' => Some(0x5A),
        'è' => Some(0x5B),
        'é' => Some(0x5C),
        'ê' => Some(0x5D),
        'ë' => Some(0x5E),
        'ì' => Some(0x5F),
        'í' => Some(0x60),
        'î' => Some(0x61),
        'ï' => Some(0x62),
        'ñ' => Some(0x63),
        'ò' => Some(0x64),
        'ó' => Some(0x65),
        'ô' => Some(0x66),
        'ö' => Some(0x67),
        'ù' => Some(0x68),
        'ú' => Some(0x69),
        'û' => Some(0x6A),
        'ü' => Some(0x6B),
        '\'' => Some(0x9B),
        '.' => Some(0xAC),
        '-' => Some(0xCC),
        '!' => Some(0xCD),
        '\n' => Some(0xFE),
        _ => None,
    }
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
