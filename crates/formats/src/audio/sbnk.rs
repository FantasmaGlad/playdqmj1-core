use alloc::vec::Vec;

use crate::audio::{
    DATA_COUNT_OFFSET, DATA_MAGIC, FileLen, TABLE_START, WAVE_ARCHIVES, check_count, record_table,
    table_file,
};
use crate::error::{FormatError, read_u16_le};
use crate::nitro::NitroHeader;

pub const SBNK_MAGIC: [u8; 4] = *b"SBNK";
pub const MAX_INSTRUMENTS: usize = 4_096;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InstrumentRecord<'a> {
    pub record_type: u8,
    pub offset: u16,
    pub data: &'a [u8],
}

pub const NOTE_PATCH_LEN: usize = 10;
pub const SUB_PATCH_LEN: usize = 12;
pub const KEY_SPLIT_REGIONS: usize = 8;
const SAMPLE_KIND: u8 = 1;
const MEMORY_KIND: u8 = 4;
const LAST_NOTE_KIND: u8 = 5;
pub const DRUM_SET_KIND: u8 = 16;
pub const KEY_SPLIT_KIND: u8 = 17;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotePatch {
    pub kind: u8,
    pub wave: u16,
    pub wave_archive: u16,
    pub base_key: u8,
    pub attack: u8,
    pub decay: u8,
    pub sustain: u8,
    pub release: u8,
    pub pan: u8,
}

impl NotePatch {
    pub fn parse(kind: u8, data: &[u8]) -> Result<Self, FormatError> {
        let bytes = data.get(..NOTE_PATCH_LEN).ok_or(FormatError::Truncated {
            expected: NOTE_PATCH_LEN,
            actual: data.len(),
        })?;
        Ok(Self {
            kind,
            wave: read_u16_le(bytes, 0)?,
            wave_archive: read_u16_le(bytes, 2)?,
            base_key: bytes[4],
            attack: bytes[5],
            decay: bytes[6],
            sustain: bytes[7],
            release: bytes[8],
            pan: bytes[9],
        })
    }

    fn write(&self, out: &mut Vec<u8>) {
        out.extend(self.wave.to_le_bytes());
        out.extend(self.wave_archive.to_le_bytes());
        out.extend([
            self.base_key,
            self.attack,
            self.decay,
            self.sustain,
            self.release,
            self.pan,
        ]);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Instrument {
    Single(NotePatch),
    DrumSet {
        low_key: u8,
        high_key: u8,
        patches: Vec<NotePatch>,
    },
    KeySplit {
        regions: [u8; KEY_SPLIT_REGIONS],
        patches: Vec<NotePatch>,
    },
}

impl Instrument {
    pub fn resolve(&self, key: u8) -> Option<&NotePatch> {
        match self {
            Self::Single(patch) => Some(patch),
            Self::DrumSet {
                low_key,
                high_key,
                patches,
            } => {
                if key < *low_key || key > *high_key {
                    return None;
                }
                patches.get(usize::from(key - *low_key))
            }
            Self::KeySplit { regions, patches } => regions
                .iter()
                .take(patches.len())
                .position(|&upper| key <= upper)
                .and_then(|idx| patches.get(idx)),
        }
    }

    const fn kind(&self) -> u8 {
        match self {
            Self::Single(patch) => patch.kind,
            Self::DrumSet { .. } => DRUM_SET_KIND,
            Self::KeySplit { .. } => KEY_SPLIT_KIND,
        }
    }

    fn checked_len(&self, record: usize) -> Result<usize, FormatError> {
        match self {
            Self::Single(patch) if patch.kind == 0 => Err(unknown_kind(0)),
            Self::Single(patch) => check_patch(patch, record).map(|()| NOTE_PATCH_LEN),
            Self::DrumSet {
                low_key,
                high_key,
                patches,
            } => {
                let span = high_key
                    .checked_sub(*low_key)
                    .ok_or(FormatError::InvalidField {
                        table: "SBNK_DRUM_SET",
                        record,
                        field: "low_key",
                        value: usize::from(*low_key),
                        max: usize::from(*high_key),
                    })?;
                check_table("SBNK_DRUM_SET", usize::from(span) + 1, patches, record)?;
                Ok(2 + patches.len() * SUB_PATCH_LEN)
            }
            Self::KeySplit { regions, patches } => {
                if let Some(offset) = misplaced_region(*regions) {
                    return Err(FormatError::InvalidBlock {
                        format: "SBNK_KEY_SPLIT",
                        offset,
                        size: KEY_SPLIT_REGIONS,
                    });
                }
                let count = regions.iter().filter(|&&upper| upper != 0).count();
                check_table("SBNK_KEY_SPLIT", count, patches, record)?;
                Ok(KEY_SPLIT_REGIONS + patches.len() * SUB_PATCH_LEN)
            }
        }
    }

    fn write(&self, out: &mut Vec<u8>) {
        let patches = match self {
            Self::Single(patch) => return patch.write(out),
            Self::DrumSet {
                low_key,
                high_key,
                patches,
            } => {
                out.extend([*low_key, *high_key]);
                patches
            }
            Self::KeySplit { regions, patches } => {
                out.extend(regions);
                patches
            }
        };
        for patch in patches {
            out.extend([patch.kind, 0]);
            patch.write(out);
        }
    }
}

fn unknown_kind(kind: u8) -> FormatError {
    FormatError::UnknownRecord {
        table: "SBNK",
        kind: u32::from(kind),
    }
}

fn check_patch(patch: &NotePatch, record: usize) -> Result<(), FormatError> {
    if patch.kind == MEMORY_KIND || patch.kind > LAST_NOTE_KIND {
        return Err(unknown_kind(patch.kind));
    }
    let archive = usize::from(patch.wave_archive);
    if patch.kind == SAMPLE_KIND && archive >= WAVE_ARCHIVES {
        return Err(FormatError::InvalidField {
            table: "SBNK",
            record,
            field: "wave_archive",
            value: archive,
            max: WAVE_ARCHIVES - 1,
        });
    }
    Ok(())
}

fn misplaced_region(regions: [u8; KEY_SPLIT_REGIONS]) -> Option<usize> {
    if regions[0] == 0 {
        return Some(0);
    }
    regions
        .windows(2)
        .position(|pair| pair[1] != 0 && (pair[0] == 0 || pair[1] <= pair[0]))
        .map(|before| before + 1)
}

fn check_table(
    table: &'static str,
    declared: usize,
    patches: &[NotePatch],
    record: usize,
) -> Result<(), FormatError> {
    if patches.len() != declared {
        return Err(FormatError::InvalidRecordCount {
            table,
            declared,
            actual: patches.len(),
        });
    }
    patches
        .iter()
        .try_for_each(|patch| check_patch(patch, record))
}

impl InstrumentRecord<'_> {
    pub fn instrument(&self) -> Result<Instrument, FormatError> {
        match self.record_type {
            1..=LAST_NOTE_KIND => {
                NotePatch::parse(self.record_type, self.data).map(Instrument::Single)
            }
            DRUM_SET_KIND => self.drum_set(),
            KEY_SPLIT_KIND => self.key_split(),
            kind => Err(unknown_kind(kind)),
        }
    }

    fn drum_set(&self) -> Result<Instrument, FormatError> {
        let [low_key, high_key, ..] = *self.data else {
            return Err(FormatError::Truncated {
                expected: 2,
                actual: self.data.len(),
            });
        };
        if high_key < low_key {
            return Err(FormatError::InvalidBlock {
                format: "SBNK_DRUM_SET",
                offset: usize::from(self.offset),
                size: 2,
            });
        }
        let count = usize::from(high_key - low_key) + 1;
        let patches = sub_patches(self.data, 2, count)?;
        Ok(Instrument::DrumSet {
            low_key,
            high_key,
            patches,
        })
    }

    fn key_split(&self) -> Result<Instrument, FormatError> {
        let head = self
            .data
            .get(..KEY_SPLIT_REGIONS)
            .ok_or(FormatError::Truncated {
                expected: KEY_SPLIT_REGIONS,
                actual: self.data.len(),
            })?;
        let mut regions = [0u8; KEY_SPLIT_REGIONS];
        regions.copy_from_slice(head);
        let count = regions.iter().take_while(|&&upper| upper != 0).count();
        let patches = sub_patches(self.data, KEY_SPLIT_REGIONS, count)?;
        Ok(Instrument::KeySplit { regions, patches })
    }
}

fn sub_patches(data: &[u8], start: usize, count: usize) -> Result<Vec<NotePatch>, FormatError> {
    let end = start + count * SUB_PATCH_LEN;
    let table = data.get(start..end).ok_or(FormatError::Truncated {
        expected: end,
        actual: data.len(),
    })?;
    table
        .as_chunks::<SUB_PATCH_LEN>()
        .0
        .iter()
        .map(|entry| NotePatch::parse(entry[0], &entry[2..]))
        .collect()
}

fn instrument_record(
    data: &[u8],
    [record_type, low, high, _]: [u8; 4],
) -> Result<Option<InstrumentRecord<'_>>, FormatError> {
    if record_type == 0 {
        return Ok(None);
    }
    let offset = u16::from_le_bytes([low, high]);
    let data = data
        .get(usize::from(offset)..)
        .ok_or(FormatError::InvalidBlock {
            format: "SBNK",
            offset: usize::from(offset),
            size: 0,
        })?;
    Ok(Some(InstrumentRecord {
        record_type,
        offset,
        data,
    }))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sbnk<'a> {
    pub version: u16,
    instruments: Vec<Option<InstrumentRecord<'a>>>,
}

impl<'a> Sbnk<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self, FormatError> {
        let header = NitroHeader::parse(data, SBNK_MAGIC, 60)?;
        let block = header.first_block(data, DATA_MAGIC, "SBNK")?;
        let instruments = record_table(block, DATA_COUNT_OFFSET, "SBNK", MAX_INSTRUMENTS)?
            .iter()
            .map(|&entry| instrument_record(data, entry))
            .collect::<Result<_, _>>()?;
        Ok(Self {
            version: header.version,
            instruments,
        })
    }

    pub fn instruments(&self) -> &[Option<InstrumentRecord<'a>>] {
        &self.instruments
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InstrumentBank<'a> {
    pub version: u16,
    pub instruments: &'a [Option<Instrument>],
}

impl InstrumentBank<'_> {
    pub fn to_bytes(&self) -> Result<Vec<u8>, FormatError> {
        check_count("SBNK", self.instruments.len(), MAX_INSTRUMENTS)?;
        let mut end = TABLE_START + self.instruments.len() * 4;
        let mut table = Vec::with_capacity(self.instruments.len());
        for (record, instrument) in self.instruments.iter().enumerate() {
            let Some(instrument) = instrument else {
                table.push([0; 4]);
                continue;
            };
            let len = instrument.checked_len(record)?;
            let offset = u16::try_from(end).map_err(|_| FormatError::InvalidField {
                table: "SBNK",
                record,
                field: "offset",
                value: end,
                max: usize::from(u16::MAX),
            })?;
            let [low, high] = offset.to_le_bytes();
            table.push([instrument.kind(), low, high, 0]);
            end += len;
        }
        let len = end.next_multiple_of(4);
        let file_len = FileLen::new("SBNK", len)?;
        let mut out = table_file(SBNK_MAGIC, self.version, "SBNK", &table, file_len)?;
        for instrument in self.instruments.iter().flatten() {
            instrument.write(&mut out);
        }
        out.resize(len, 0);
        Ok(out)
    }
}
