use alloc::vec::Vec;

use crate::error::{FormatError, check_magic, read_u16_le, read_u32_le};

pub const SBNK_MAGIC: [u8; 4] = *b"SBNK";
pub const DATA_MAGIC: [u8; 4] = *b"DATA";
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
}

impl InstrumentRecord<'_> {
    pub fn instrument(&self) -> Result<Instrument, FormatError> {
        match self.record_type {
            1..=5 => NotePatch::parse(self.record_type, self.data).map(Instrument::Single),
            DRUM_SET_KIND => self.drum_set(),
            KEY_SPLIT_KIND => self.key_split(),
            kind => Err(FormatError::UnknownRecord {
                table: "SBNK",
                kind: u32::from(kind),
            }),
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sbnk<'a> {
    pub version: u16,
    instruments: Vec<Option<InstrumentRecord<'a>>>,
}

impl<'a> Sbnk<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self, FormatError> {
        check_magic(data, SBNK_MAGIC)?;
        if data.len() < 60 {
            return Err(FormatError::Truncated {
                expected: 60,
                actual: data.len(),
            });
        }
        let bom = read_u16_le(data, 4)?;
        if bom != 0xFEFF {
            return Err(FormatError::InvalidBom(bom));
        }
        let version = read_u16_le(data, 6)?;
        let header_size = usize::from(read_u16_le(data, 12)?);
        let data_block = data.get(header_size..).ok_or(FormatError::InvalidBlock {
            format: "SBNK",
            offset: header_size,
            size: 0,
        })?;
        check_magic(data_block, DATA_MAGIC)?;
        let count = read_u32_le(data_block, 40)? as usize;
        if count > MAX_INSTRUMENTS {
            return Err(FormatError::TooManyRecords {
                table: "SBNK",
                count,
                max: MAX_INSTRUMENTS,
            });
        }
        let table_start = header_size + 44;
        let table_end = table_start + count * 4;
        if data.len() < table_end {
            return Err(FormatError::Truncated {
                expected: table_end,
                actual: data.len(),
            });
        }
        let mut instruments = Vec::with_capacity(count);
        for idx in 0..count {
            let entry_pos = table_start + idx * 4;
            let record_type = data[entry_pos];
            let offset = read_u16_le(data, entry_pos + 1)?;
            if record_type == 0 {
                instruments.push(None);
                continue;
            }
            let slice = data
                .get(usize::from(offset)..)
                .ok_or(FormatError::InvalidBlock {
                    format: "SBNK",
                    offset: usize::from(offset),
                    size: 0,
                })?;
            instruments.push(Some(InstrumentRecord {
                record_type,
                offset,
                data: slice,
            }));
        }
        Ok(Self {
            version,
            instruments,
        })
    }

    pub fn instruments(&self) -> &[Option<InstrumentRecord<'a>>] {
        &self.instruments
    }
}
