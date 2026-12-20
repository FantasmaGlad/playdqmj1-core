use core::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SaveError {
    InvalidLength { expected: usize, actual: usize },
    InvalidMagic { expected: [u8; 4], actual: [u8; 4] },
    UnsupportedVersion { expected: u32, actual: u32 },
    InvalidDeclaredSize { expected: u32, actual: u32 },
    ChecksumMismatch { expected: u32, actual: u32 },
    SlotOutOfBounds { offset: usize, len: usize },
}

impl fmt::Display for SaveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidLength { expected, actual } => {
                write!(
                    f,
                    "save buffer length mismatch: expected {expected}, got {actual}"
                )
            }
            Self::InvalidMagic { expected, actual } => {
                write!(
                    f,
                    "save magic mismatch: expected {expected:?}, got {actual:?}"
                )
            }
            Self::UnsupportedVersion { expected, actual } => {
                write!(
                    f,
                    "save version mismatch: expected {expected:#010x}, got {actual:#010x}"
                )
            }
            Self::InvalidDeclaredSize { expected, actual } => {
                write!(
                    f,
                    "save size header mismatch: expected {expected:#x}, got {actual:#x}"
                )
            }
            Self::ChecksumMismatch { expected, actual } => {
                write!(
                    f,
                    "save checksum mismatch: expected {expected:#010x}, got {actual:#010x}"
                )
            }
            Self::SlotOutOfBounds { offset, len } => {
                write!(f, "save slot at {offset:#x} exceeds image length {len:#x}")
            }
        }
    }
}

impl core::error::Error for SaveError {}
