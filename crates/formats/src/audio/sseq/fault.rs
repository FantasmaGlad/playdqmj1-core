use core::fmt;

use crate::error::FormatError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SequenceError {
    InvalidArgument { code: u8, value: i64 },
    LongLength { code: u8 },
    MisplacedCommand { recorded: u32, written: usize },
    UnknownTarget { at: u32, target: u32 },
    UnendedSequence { commands: usize },
}

impl fmt::Display for SequenceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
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

impl core::error::Error for SequenceError {}

impl From<SequenceError> for FormatError {
    fn from(error: SequenceError) -> Self {
        Self::Sequence(error)
    }
}
