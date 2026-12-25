use alloc::vec::Vec;

use crate::audio::swar::{Swav, WaveEncoding};
use crate::error::FormatError;

pub const ADPCM_HEADER_LEN: usize = 4;
pub const ADPCM_MAX_STEP_INDEX: u8 = 88;

const INDEX_TABLE: [i8; 8] = [-1, -1, -1, -1, 2, 4, 6, 8];

const STEP_TABLE: [i32; 89] = [
    7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55, 60, 66,
    73, 80, 88, 97, 107, 118, 130, 143, 157, 173, 190, 209, 230, 253, 279, 307, 337, 371, 408, 449,
    494, 544, 598, 658, 724, 796, 876, 963, 1060, 1166, 1282, 1411, 1552, 1707, 1878, 2066, 2272,
    2499, 2749, 3024, 3327, 3660, 4026, 4428, 4871, 5358, 5894, 6484, 7132, 7845, 8630, 9493,
    10442, 11487, 12635, 13899, 15289, 16818, 18500, 20350, 22385, 24623, 27086, 29794, 32767,
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PcmWave {
    pub sample_rate: u16,
    pub loops: bool,
    pub loop_start: usize,
    pub samples: Vec<i16>,
}

pub fn decode_wave(swav: &Swav<'_>) -> Result<PcmWave, FormatError> {
    let raw = swav.samples;
    let (samples, loop_start) = match swav.encoding {
        WaveEncoding::Pcm8 => (
            raw.iter()
                .map(|&b| i16::from(i8::from_le_bytes([b])) << 8)
                .collect(),
            usize::from(swav.loop_start) * 4,
        ),
        WaveEncoding::Pcm16 => (
            raw.as_chunks::<2>()
                .0
                .iter()
                .map(|pair| i16::from_le_bytes(*pair))
                .collect(),
            usize::from(swav.loop_start) * 2,
        ),
        WaveEncoding::ImaAdpcm => (
            decode_ima_adpcm(raw)?,
            usize::from(swav.loop_start).saturating_sub(1) * 8,
        ),
        WaveEncoding::Unknown(kind) => {
            return Err(FormatError::UnknownRecord {
                table: "SWAV",
                kind: u32::from(kind),
            });
        }
    };
    if swav.loops && loop_start >= samples.len() {
        return Err(FormatError::InvalidBlock {
            format: "SWAV_loop",
            offset: loop_start,
            size: samples.len(),
        });
    }
    Ok(PcmWave {
        sample_rate: swav.sample_rate,
        loops: swav.loops,
        loop_start,
        samples,
    })
}

pub(crate) fn split_adpcm(data: &[u8]) -> Result<(i16, u8, &[u8]), FormatError> {
    let [p0, p1, step, _, payload @ ..] = data else {
        return Err(FormatError::Truncated {
            expected: ADPCM_HEADER_LEN,
            actual: data.len(),
        });
    };
    if *step > ADPCM_MAX_STEP_INDEX {
        return Err(FormatError::InvalidBlock {
            format: "SWAV_adpcm",
            offset: 2,
            size: usize::from(*step),
        });
    }
    Ok((i16::from_le_bytes([*p0, *p1]), *step, payload))
}

pub fn decode_ima_adpcm(data: &[u8]) -> Result<Vec<i16>, FormatError> {
    let (first, step, payload) = split_adpcm(data)?;
    let mut predictor = i32::from(first);
    let mut index = usize::from(step);
    let mut out = Vec::with_capacity(payload.len() * 2);
    for &byte in payload {
        for nibble in [byte & 0x0F, byte >> 4] {
            let step = STEP_TABLE[index];
            let mut diff = step >> 3;
            if nibble & 1 != 0 {
                diff += step >> 2;
            }
            if nibble & 2 != 0 {
                diff += step >> 1;
            }
            if nibble & 4 != 0 {
                diff += step;
            }
            predictor = if nibble & 8 != 0 {
                (predictor - diff).max(-0x7FFF)
            } else {
                (predictor + diff).min(0x7FFF)
            };
            let next = index.cast_signed() + isize::from(INDEX_TABLE[usize::from(nibble & 7)]);
            index = next
                .clamp(0, isize::from(ADPCM_MAX_STEP_INDEX))
                .cast_unsigned();
            out.push(i16::try_from(predictor).unwrap_or(i16::MAX));
        }
    }
    Ok(out)
}
