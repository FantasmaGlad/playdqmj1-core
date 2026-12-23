use crate::error::FormatError;

pub const EFFECT_PHASES: usize = 9;
pub const EFFECT_ACTIONS: usize = 256;
pub const EFFECT_CUE_SIZE: usize = 7;
pub const EFFECT_TABLE_LEN: usize = EFFECT_PHASES * 2 * EFFECT_ACTIONS * EFFECT_CUE_SIZE;
pub const WHIP_EFFECT_TABLE_LEN: usize = EFFECT_PHASES * 2 * EFFECT_CUE_SIZE;

const SILENT: u8 = 0xFF;
const LIMITS: [(&str, u8); 4] = [
    ("posture", 15),
    ("motion", 13),
    ("effect", 234),
    ("camera", 14),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EffectPhase {
    Launch = 0,
    Blow = 1,
    CriticalBlow = 2,
    Aftermath = 3,
    FirstVariant = 4,
    SecondVariant = 5,
    ItemLaunch = 6,
    ItemOnAlly = 7,
    ItemOnFoe = 8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EffectCue {
    pub posture: u8,
    pub motion: u8,
    pub effect: u8,
    pub camera: u8,
    pub sequence: Option<u8>,
    pub stream: Option<u8>,
}

impl EffectCue {
    fn new(raw: [u8; EFFECT_CUE_SIZE]) -> Self {
        let [posture, motion, effect, camera, sequence, stream, _] = raw;
        let sound = |number| Some(number).filter(|&number| number != SILENT);
        Self {
            posture,
            motion,
            effect,
            camera,
            sequence: sound(sequence),
            stream: sound(stream),
        }
    }
}

fn parse_cues<'a>(
    table: &'static str,
    data: &'a [u8],
    expected: usize,
) -> Result<&'a [[u8; EFFECT_CUE_SIZE]], FormatError> {
    if data.len() != expected {
        return Err(FormatError::InvalidLength {
            table,
            expected,
            actual: data.len(),
        });
    }
    let cues = data.as_chunks().0;
    for (record, cue) in cues.iter().enumerate() {
        for (value, (field, max)) in cue.iter().zip(LIMITS) {
            if *value > max {
                return Err(FormatError::InvalidField {
                    table,
                    record,
                    field,
                    value: usize::from(*value),
                    max: usize::from(max),
                });
            }
        }
    }
    Ok(cues)
}

const fn block(phase: EffectPhase, foe: bool) -> usize {
    phase as usize * 2 + foe as usize
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EffectTable<'a> {
    cues: &'a [[u8; EFFECT_CUE_SIZE]],
}

impl<'a> EffectTable<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self, FormatError> {
        let cues = parse_cues("BtlEfcTbl", data, EFFECT_TABLE_LEN)?;
        Ok(Self { cues })
    }

    pub fn cue(&self, phase: EffectPhase, foe: bool, action: u8) -> EffectCue {
        EffectCue::new(self.cues[block(phase, foe) * EFFECT_ACTIONS + usize::from(action)])
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WhipEffectTable<'a> {
    cues: &'a [[u8; EFFECT_CUE_SIZE]],
}

impl<'a> WhipEffectTable<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self, FormatError> {
        let cues = parse_cues("BtlEfcTblWhip", data, WHIP_EFFECT_TABLE_LEN)?;
        Ok(Self { cues })
    }

    pub fn cue(&self, phase: EffectPhase, foe: bool) -> EffectCue {
        EffectCue::new(self.cues[block(phase, foe)])
    }
}
