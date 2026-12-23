use alloc::vec::Vec;

use super::argument::{Argument, Encoding, Prefix, Reader};
use super::fault::SequenceError;
use crate::error::FormatError;

const RANDOM_PREFIX: u8 = 0xA0;
const VARIABLE_PREFIX: u8 = 0xA1;
const CONDITION_PREFIX: u8 = 0xA2;
const WAIT: u8 = 0x80;
const PROGRAM: u8 = 0x81;
const OPEN_TRACK: u8 = 0x93;
const JUMP: u8 = 0x94;
const CALL: u8 = 0x95;
const REPEAT: u8 = 0xFC;
const RETURN: u8 = 0xFD;
const END: u8 = 0xFF;
const LARGEST_ADDRESS: u32 = 0x00FF_FFFF;

macro_rules! codes {
    ($name:ident { $($variant:ident = $code:literal,)+ }) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum $name {
            $($variant,)+
        }

        impl $name {
            pub const fn code(self) -> u8 {
                match self {
                    $(Self::$variant => $code,)+
                }
            }

            pub const fn from_code(code: u8) -> Option<Self> {
                match code {
                    $($code => Some(Self::$variant),)+
                    _ => None,
                }
            }
        }
    };
}

codes!(Operation {
    Assign = 0xB0,
    Add = 0xB1,
    Subtract = 0xB2,
    Multiply = 0xB3,
    Divide = 0xB4,
    Shift = 0xB5,
    Draw = 0xB6,
    IsEqual = 0xB8,
    IsAtLeast = 0xB9,
    IsAbove = 0xBA,
    IsAtMost = 0xBB,
    IsBelow = 0xBC,
    Differs = 0xBD,
});

codes!(Control {
    Pan = 0xC0,
    Volume = 0xC1,
    PlayerVolume = 0xC2,
    Transpose = 0xC3,
    Bend = 0xC4,
    BendRange = 0xC5,
    Priority = 0xC6,
    NotesWait = 0xC7,
    Tie = 0xC8,
    PortamentoKey = 0xC9,
    ModulationDepth = 0xCA,
    ModulationSpeed = 0xCB,
    ModulationTarget = 0xCC,
    ModulationRange = 0xCD,
    Portamento = 0xCE,
    PortamentoTime = 0xCF,
    Attack = 0xD0,
    Decay = 0xD1,
    Sustain = 0xD2,
    Release = 0xD3,
    Repeat = 0xD4,
    Expression = 0xD5,
    Mute = 0xD7,
    ModulationDelay = 0xE0,
    Tempo = 0xE1,
    Sweep = 0xE3,
});

impl Control {
    const fn encoding(self) -> Encoding {
        match self {
            Self::Transpose | Self::Bend => Encoding::SignedByte,
            Self::ModulationDelay | Self::Tempo => Encoding::Word,
            Self::Sweep => Encoding::SignedWord,
            _ => Encoding::Byte,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    Note {
        key: u8,
        velocity: u8,
        length: Argument,
    },
    Wait(Argument),
    Program(Argument),
    OpenTrack {
        track: u8,
        target: u32,
    },
    Jump(u32),
    Call(u32),
    Compute {
        operation: Operation,
        variable: u8,
        value: Argument,
    },
    Set {
        control: Control,
        value: Argument,
    },
    Repeat,
    Return,
    End,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Instruction {
    pub conditional: bool,
    pub command: Command,
}

impl From<Command> for Instruction {
    fn from(command: Command) -> Self {
        Self {
            conditional: false,
            command,
        }
    }
}

impl Instruction {
    pub fn read(bytes: &[u8]) -> Result<(Self, usize), FormatError> {
        let mut reader = Reader::new(bytes);
        let mut code = reader.byte()?;
        let conditional = code == CONDITION_PREFIX;
        if conditional {
            code = reader.byte()?;
        }
        let prefix = match code {
            RANDOM_PREFIX => Prefix::Random,
            VARIABLE_PREFIX => Prefix::Variable,
            _ => Prefix::None,
        };
        if prefix != Prefix::None {
            code = reader.byte()?;
        }
        let command = Command::read(code, prefix, &mut reader)?;
        let instruction = Self {
            conditional,
            command,
        };
        Ok((instruction, reader.at))
    }

    pub fn write(&self, out: &mut Vec<u8>) -> Result<(), FormatError> {
        let start = out.len();
        if self.conditional {
            out.push(CONDITION_PREFIX);
        }
        let written = self.command.write(out);
        if written.is_err() {
            out.truncate(start);
        }
        written
    }
}

impl Command {
    fn read(code: u8, prefix: Prefix, reader: &mut Reader<'_>) -> Result<Self, FormatError> {
        let unknown = FormatError::UnknownRecord {
            table: "SSEQ",
            kind: u32::from(code),
        };
        if prefix != Prefix::None && !takes_an_argument(code) {
            return Err(unknown);
        }
        Ok(match code {
            0..=0x7F => Self::Note {
                key: code,
                velocity: reader.byte()?,
                length: reader.argument(code, Encoding::Length, prefix)?,
            },
            WAIT => Self::Wait(reader.argument(code, Encoding::Length, prefix)?),
            PROGRAM => Self::Program(reader.argument(code, Encoding::Length, prefix)?),
            OPEN_TRACK => Self::OpenTrack {
                track: reader.byte()?,
                target: reader.address()?,
            },
            JUMP => Self::Jump(reader.address()?),
            CALL => Self::Call(reader.address()?),
            REPEAT => Self::Repeat,
            RETURN => Self::Return,
            END => Self::End,
            _ => {
                if let Some(operation) = Operation::from_code(code) {
                    let variable = reader.byte()?;
                    let value = reader.argument(code, Encoding::SignedWord, prefix)?;
                    return Ok(Self::Compute {
                        operation,
                        variable,
                        value,
                    });
                }
                let control = Control::from_code(code).ok_or(unknown)?;
                let value = reader.argument(code, control.encoding(), prefix)?;
                Self::Set { control, value }
            }
        })
    }

    fn write(self, out: &mut Vec<u8>) -> Result<(), FormatError> {
        match self {
            Self::Note {
                key,
                velocity,
                length,
            } => {
                if key > 0x7F {
                    let value = i64::from(key);
                    return Err(SequenceError::InvalidArgument { code: key, value }.into());
                }
                open(out, key, length);
                out.push(velocity);
                length.write(key, Encoding::Length, out)
            }
            Self::Wait(value) => write_one(WAIT, value, Encoding::Length, out),
            Self::Program(value) => write_one(PROGRAM, value, Encoding::Length, out),
            Self::OpenTrack { track, target } => {
                let start = out.len();
                write_address(OPEN_TRACK, target, out)?;
                out.insert(start + 1, track);
                Ok(())
            }
            Self::Jump(target) => write_address(JUMP, target, out),
            Self::Call(target) => write_address(CALL, target, out),
            Self::Compute {
                operation,
                variable,
                value,
            } => {
                open(out, operation.code(), value);
                out.push(variable);
                value.write(operation.code(), Encoding::SignedWord, out)
            }
            Self::Set { control, value } => {
                write_one(control.code(), value, control.encoding(), out)
            }
            Self::Repeat | Self::Return | Self::End => {
                out.push(match self {
                    Self::Repeat => REPEAT,
                    Self::Return => RETURN,
                    _ => END,
                });
                Ok(())
            }
        }
    }
}

impl Instruction {
    pub(super) const fn target(&self) -> Option<u32> {
        match self.command {
            Command::OpenTrack { target, .. } | Command::Jump(target) | Command::Call(target) => {
                Some(target)
            }
            _ => None,
        }
    }

    pub(super) const fn ends_its_track(&self) -> bool {
        let leaves = matches!(
            self.command,
            Command::End | Command::Return | Command::Jump(_)
        );
        leaves && !self.conditional
    }
}

const fn takes_an_argument(code: u8) -> bool {
    !matches!(code, OPEN_TRACK | JUMP | CALL | REPEAT | RETURN | END)
}

fn open(out: &mut Vec<u8>, code: u8, argument: Argument) {
    match argument.prefix() {
        Prefix::Random => out.push(RANDOM_PREFIX),
        Prefix::Variable => out.push(VARIABLE_PREFIX),
        Prefix::None => {}
    }
    out.push(code);
}

fn write_one(
    code: u8,
    value: Argument,
    encoding: Encoding,
    out: &mut Vec<u8>,
) -> Result<(), FormatError> {
    open(out, code, value);
    value.write(code, encoding, out)
}

fn write_address(code: u8, target: u32, out: &mut Vec<u8>) -> Result<(), FormatError> {
    if target > LARGEST_ADDRESS {
        let value = i64::from(target);
        return Err(SequenceError::InvalidArgument { code, value }.into());
    }
    let [low, middle, high, _] = target.to_le_bytes();
    out.extend([code, low, middle, high]);
    Ok(())
}
