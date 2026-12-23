use alloc::vec::Vec;

use super::command::Instruction;
use crate::error::{FormatError, read_u16_le};

const RESERVE_TRACKS: u8 = 0xFE;
const RESERVATION_LEN: usize = 3;
const ALIGNMENT: usize = 4;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Script {
    pub reserved_tracks: Option<u16>,
    pub instructions: Vec<(u32, Instruction)>,
}

impl Script {
    pub fn reserved_tracks(bytecode: &[u8]) -> Option<u16> {
        let reserves = bytecode.first() == Some(&RESERVE_TRACKS);
        reserves.then(|| read_u16_le(bytecode, 1).ok()).flatten()
    }

    pub const fn reservation(tracks: u16) -> [u8; RESERVATION_LEN] {
        let [low, high] = tracks.to_le_bytes();
        [RESERVE_TRACKS, low, high]
    }

    pub const fn first_instruction(reserved_tracks: Option<u16>) -> usize {
        if reserved_tracks.is_some() {
            RESERVATION_LEN
        } else {
            0
        }
    }

    pub fn read(bytecode: &[u8]) -> Result<Self, FormatError> {
        let reserved_tracks = Self::reserved_tracks(bytecode);
        let mut at = Self::first_instruction(reserved_tracks);
        let mut instructions = Vec::new();
        while !is_padding(bytecode, at) {
            let place = u32::try_from(at).map_err(|_| FormatError::InvalidBlock {
                format: "SSEQ",
                offset: at,
                size: bytecode.len(),
            })?;
            let (instruction, len) = Instruction::read(&bytecode[at..])?;
            instructions.push((place, instruction));
            at += len;
        }
        Ok(Self {
            reserved_tracks,
            instructions,
        })
    }

    pub fn to_bytecode(&self) -> Result<Vec<u8>, FormatError> {
        let mut out = Vec::new();
        if let Some(tracks) = self.reserved_tracks {
            out.extend(Self::reservation(tracks));
        }
        for (_, instruction) in &self.instructions {
            instruction.write(&mut out)?;
        }
        out.resize(out.len().next_multiple_of(ALIGNMENT), 0);
        Ok(out)
    }
}

fn is_padding(bytecode: &[u8], at: usize) -> bool {
    let left = &bytecode[at..];
    let gap = at.next_multiple_of(ALIGNMENT) - at;
    left.is_empty() || left.len() == gap && left.iter().all(|&byte| byte == 0)
}
