use alloc::format;
use core::fmt::{self, Write as _};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ResourceName<'a>(&'a [u8]);

impl<'a> ResourceName<'a> {
    pub fn from_padded(field: &'a [u8]) -> Self {
        let end = field.iter().position(|&b| b == 0).unwrap_or(field.len());
        Self(&field[..end])
    }

    pub const fn as_bytes(&self) -> &'a [u8] {
        self.0
    }

    pub fn matches_text(&self, text: &str) -> bool {
        match core::str::from_utf8(self.0) {
            Ok(name) if !name.contains('{') => name == text,
            _ => format!("{self}") == text,
        }
    }
}

impl fmt::Display for ResourceName<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for chunk in self.0.utf8_chunks() {
            for ch in chunk.valid().chars() {
                match ch {
                    '{' => f.write_str("{7b}")?,
                    _ => f.write_char(ch)?,
                }
            }
            for byte in chunk.invalid() {
                write!(f, "{{{byte:02x}}}")?;
            }
        }
        Ok(())
    }
}

impl fmt::Debug for ResourceName<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match core::str::from_utf8(self.0) {
            Ok(name) => fmt::Debug::fmt(name, f),
            Err(_) => write!(f, "\"{}\"", self.0.escape_ascii()),
        }
    }
}
