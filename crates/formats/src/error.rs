use core::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FormatError {
    Truncated {
        expected: usize,
        actual: usize,
    },
    InvalidMagic {
        expected: [u8; 4],
        actual: [u8; 4],
    },
    InvalidLength {
        table: &'static str,
        expected: usize,
        actual: usize,
    },
    InvalidAlignment {
        table: &'static str,
        size: usize,
        stride: usize,
    },
    TooManyRecords {
        table: &'static str,
        count: usize,
        max: usize,
    },
    InvalidRecordCount {
        table: &'static str,
        declared: usize,
        actual: usize,
    },
    InvalidBlock {
        format: &'static str,
        offset: usize,
        size: usize,
    },
    MissingBlock {
        format: &'static str,
        magic: [u8; 4],
    },
    InvalidBom(u16),
    UnknownRecord {
        table: &'static str,
        kind: u32,
    },
    InvalidField {
        table: &'static str,
        record: usize,
        field: &'static str,
        value: usize,
        max: usize,
    },
    InvalidName {
        table: &'static str,
        record: usize,
    },
    InvalidPointer {
        table: &'static str,
        record: usize,
        address: u32,
    },
    TruncatedCommand {
        code: u8,
        expected: usize,
        actual: usize,
    },
    InvalidArgument {
        code: u8,
        value: i64,
    },
    LongLength {
        code: u8,
    },
    MisplacedCommand {
        recorded: u32,
        written: usize,
    },
    UnknownTarget {
        at: u32,
        target: u32,
    },
    UnendedSequence {
        commands: usize,
    },
}

impl fmt::Display for FormatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Truncated { expected, actual } => {
                write!(f, "truncated buffer: need {expected} bytes, got {actual}")
            }
            Self::InvalidMagic { expected, actual } => {
                write!(f, "invalid magic: expected {expected:?}, got {actual:?}")
            }
            Self::InvalidLength {
                table,
                expected,
                actual,
            } => {
                write!(
                    f,
                    "{table} length mismatch: expected {expected} bytes, got {actual}"
                )
            }
            Self::InvalidAlignment {
                table,
                size,
                stride,
            } => {
                write!(
                    f,
                    "{table} size {size} is not a multiple of stride {stride}"
                )
            }
            Self::TooManyRecords { table, count, max } => {
                write!(f, "{table} record count {count} exceeds max {max}")
            }
            Self::InvalidRecordCount {
                table,
                declared,
                actual,
            } => {
                write!(
                    f,
                    "{table} declared {declared} records, buffer holds {actual}"
                )
            }
            Self::InvalidBlock {
                format,
                offset,
                size,
            } => {
                write!(
                    f,
                    "invalid {format} block: offset={offset:#x}, size={size:#x}"
                )
            }
            Self::MissingBlock { format, magic } => {
                write!(f, "{format} has no {magic:?} block")
            }
            Self::InvalidBom(bom) => write!(f, "invalid byte order mark: {bom:#06x}"),
            Self::UnknownRecord { table, kind } => {
                write!(f, "unknown {table} record kind {kind:#x}")
            }
            Self::InvalidField {
                table,
                record,
                field,
                value,
                max,
            } => {
                write!(
                    f,
                    "{table} record {record} has {field} {value}, above {max}"
                )
            }
            Self::InvalidName { table, record } => {
                write!(f, "{table} record {record} is not a name")
            }
            Self::InvalidPointer {
                table,
                record,
                address,
            } => {
                write!(
                    f,
                    "{table} record {record} points outside, at {address:#010x}"
                )
            }
            Self::TruncatedCommand {
                code,
                expected,
                actual,
            } => {
                write!(
                    f,
                    "text command {code:#04x} takes {expected} arguments, got {actual}"
                )
            }
            Self::InvalidArgument { code, value } => {
                write!(f, "sequence command {code:#04x} cannot carry {value}")
            }
            Self::LongLength { code } => write!(
                f,
                "sequence command {code:#04x} has a length that starts with an empty byte or takes more than four"
            ),
            Self::MisplacedCommand { recorded, written } => write!(
                f,
                "sequence command recorded at {recorded} would be written at {written}"
            ),
            Self::UnknownTarget { at, target } => write!(
                f,
                "sequence command at {at} leads to {target}, where no command starts"
            ),
            Self::UnendedSequence { commands } => {
                write!(f, "sequence of {commands} commands runs past its last one")
            }
        }
    }
}

impl core::error::Error for FormatError {}

pub(crate) fn read_u16_le(data: &[u8], offset: usize) -> Result<u16, FormatError> {
    let end = offset.checked_add(2).ok_or(FormatError::Truncated {
        expected: usize::MAX,
        actual: data.len(),
    })?;
    let bytes = data.get(offset..end).ok_or(FormatError::Truncated {
        expected: end,
        actual: data.len(),
    })?;
    Ok(u16::from_le_bytes([bytes[0], bytes[1]]))
}

pub(crate) fn read_u32_le(data: &[u8], offset: usize) -> Result<u32, FormatError> {
    let end = offset.checked_add(4).ok_or(FormatError::Truncated {
        expected: usize::MAX,
        actual: data.len(),
    })?;
    let bytes = data.get(offset..end).ok_or(FormatError::Truncated {
        expected: end,
        actual: data.len(),
    })?;
    Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

pub(crate) fn check_magic(data: &[u8], expected: [u8; 4]) -> Result<(), FormatError> {
    let head = data.get(0..4).ok_or(FormatError::Truncated {
        expected: 4,
        actual: data.len(),
    })?;
    let actual = [head[0], head[1], head[2], head[3]];
    if actual != expected {
        return Err(FormatError::InvalidMagic { expected, actual });
    }
    Ok(())
}
