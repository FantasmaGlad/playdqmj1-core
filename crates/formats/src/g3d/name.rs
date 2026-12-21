use alloc::format;
use core::fmt;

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
}

impl fmt::Display for ResourceName<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for chunk in self.0.utf8_chunks() {
            f.write_str(chunk.valid())?;
            for byte in chunk.invalid() {
                write!(f, "{{{byte:02x}}}")?;
            }
        }
        Ok(())
    }
}

impl fmt::Debug for ResourceName<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "\"{self}\"")
    }
}

impl PartialEq<str> for ResourceName<'_> {
    fn eq(&self, text: &str) -> bool {
        match core::str::from_utf8(self.0) {
            Ok(name) => name == text,
            Err(_) => format!("{self}") == text,
        }
    }
}
