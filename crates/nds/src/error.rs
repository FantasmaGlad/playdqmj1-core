use core::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NdsError {
    Truncated {
        expected: usize,
        actual: usize,
    },
    InvalidRange {
        section: &'static str,
        offset: usize,
        size: usize,
    },
    InvalidLogoCrc {
        expected: u16,
        actual: u16,
    },
    InvalidHeaderCrc {
        expected: u16,
        actual: u16,
    },
    InvalidBannerCrc {
        expected: u16,
        actual: u16,
    },
    UnsupportedBannerVersion(u16),
    UnsupportedRegion([u8; 4]),
    InvalidTableAlignment {
        section: &'static str,
        size: usize,
        stride: usize,
    },
    TooManyEntries {
        section: &'static str,
        count: usize,
        max: usize,
    },
    InvalidDirectoryId(u16),
    DirectoryCycle(u16),
    DirectoryDepthExceeded(usize),
    InvalidFileId {
        file_id: usize,
        fat_count: usize,
    },
    InvalidFileName,
    InvalidMagic {
        expected: &'static [u8; 4],
        actual: [u8; 4],
    },
    EntryOutOfBounds {
        index: usize,
        offset: usize,
        size: usize,
    },
}

impl fmt::Display for NdsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Truncated { expected, actual } => {
                write!(f, "truncated input: need {expected} bytes, got {actual}")
            }
            Self::InvalidRange {
                section,
                offset,
                size,
            } => {
                write!(
                    f,
                    "invalid {section} range: offset={offset:#x}, size={size:#x}"
                )
            }
            Self::InvalidLogoCrc { expected, actual } => {
                write!(
                    f,
                    "logo crc16 mismatch: expected {expected:#06x}, got {actual:#06x}"
                )
            }
            Self::InvalidHeaderCrc { expected, actual } => {
                write!(
                    f,
                    "header crc16 mismatch: expected {expected:#06x}, got {actual:#06x}"
                )
            }
            Self::InvalidBannerCrc { expected, actual } => {
                write!(
                    f,
                    "banner crc16 mismatch: expected {expected:#06x}, got {actual:#06x}"
                )
            }
            Self::UnsupportedBannerVersion(version) => {
                write!(f, "unsupported banner version: {version:#06x}")
            }
            Self::UnsupportedRegion(code) => {
                write!(f, "unsupported game code: {code:?}")
            }
            Self::InvalidTableAlignment {
                section,
                size,
                stride,
            } => {
                write!(f, "{section} size {size} is not a multiple of {stride}")
            }
            Self::TooManyEntries {
                section,
                count,
                max,
            } => {
                write!(f, "{section} entry count {count} exceeds limit {max}")
            }
            Self::InvalidDirectoryId(id) => write!(f, "invalid fnt directory id: {id:#06x}"),
            Self::DirectoryCycle(id) => write!(f, "cycle detected at fnt directory {id:#06x}"),
            Self::DirectoryDepthExceeded(max) => {
                write!(f, "fnt directory depth exceeded limit {max}")
            }
            Self::InvalidFileId { file_id, fat_count } => {
                write!(
                    f,
                    "file id {file_id} out of range (fat has {fat_count} entries)"
                )
            }
            Self::InvalidFileName => write!(f, "invalid ascii file name in archive"),
            Self::InvalidMagic { expected, actual } => {
                write!(f, "magic mismatch: expected {expected:?}, got {actual:?}")
            }
            Self::EntryOutOfBounds {
                index,
                offset,
                size,
            } => {
                write!(
                    f,
                    "entry {index} out of bounds: offset={offset:#x}, size={size:#x}"
                )
            }
        }
    }
}

impl core::error::Error for NdsError {}

pub(crate) fn slice_range<'a>(
    data: &'a [u8],
    section: &'static str,
    offset: usize,
    size: usize,
) -> Result<&'a [u8], NdsError> {
    let end = offset.checked_add(size).ok_or(NdsError::InvalidRange {
        section,
        offset,
        size,
    })?;
    data.get(offset..end).ok_or(NdsError::InvalidRange {
        section,
        offset,
        size,
    })
}

pub(crate) fn read_u16_le(data: &[u8], offset: usize) -> Result<u16, NdsError> {
    let end = offset.checked_add(2).ok_or(NdsError::Truncated {
        expected: usize::MAX,
        actual: data.len(),
    })?;
    let bytes = data.get(offset..end).ok_or(NdsError::Truncated {
        expected: end,
        actual: data.len(),
    })?;
    Ok(u16::from_le_bytes([bytes[0], bytes[1]]))
}

pub(crate) fn read_u32_le(data: &[u8], offset: usize) -> Result<u32, NdsError> {
    let end = offset.checked_add(4).ok_or(NdsError::Truncated {
        expected: usize::MAX,
        actual: data.len(),
    })?;
    let bytes = data.get(offset..end).ok_or(NdsError::Truncated {
        expected: end,
        actual: data.len(),
    })?;
    Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}
