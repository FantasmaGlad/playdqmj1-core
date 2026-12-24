use alloc::vec;
use alloc::vec::Vec;

use crate::checksum::{CHECKSUM_BYTE_LEN, CHECKSUM_START_OFFSET, compute_slot_checksum};
use crate::error::SaveError;

pub const SAVE_MAGIC: [u8; 4] = *b"DQM\0";
pub const SAVE_VERSION: u32 = 0x0001_0200;
pub const SAVE_SLOT_SIZE: usize = 0xA644;
pub const SAVE_SLOT_SIZE_U32: u32 = 0xA644;
pub const SAVE_FLASH_SIZE: usize = 0x40000;
const FLASH_PAGE_SIZE: usize = 0x100;
pub const SAVE_SLOT_STRIDE: usize = SAVE_SLOT_SIZE.next_multiple_of(FLASH_PAGE_SIZE);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlayTime {
    pub frames: u8,
    pub seconds: u8,
    pub minutes: u8,
    pub hours: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveHeader {
    pub version: u32,
    pub declared_size: u32,
    pub checksum: u32,
    pub rtc_date_raw: [u8; 16],
    pub rtc_time_raw: [u8; 12],
    pub play_time_bits: u32,
    pub summary_tail: [u8; 0x40],
}

impl SaveHeader {
    fn parse(slot: &[u8]) -> Result<Self, SaveError> {
        let magic = [slot[0], slot[1], slot[2], slot[3]];
        if magic != SAVE_MAGIC {
            return Err(SaveError::InvalidMagic {
                expected: SAVE_MAGIC,
                actual: magic,
            });
        }
        let version = read_u32(slot, 4);
        if version != SAVE_VERSION {
            return Err(SaveError::UnsupportedVersion {
                expected: SAVE_VERSION,
                actual: version,
            });
        }
        let declared_size = read_u32(slot, 8);
        if declared_size != SAVE_SLOT_SIZE_U32 {
            return Err(SaveError::InvalidDeclaredSize {
                expected: SAVE_SLOT_SIZE_U32,
                actual: declared_size,
            });
        }
        let mut rtc_date_raw = [0u8; 16];
        rtc_date_raw.copy_from_slice(&slot[0x10..0x20]);
        let mut rtc_time_raw = [0u8; 12];
        rtc_time_raw.copy_from_slice(&slot[0x20..0x2C]);
        let mut summary_tail = [0u8; 0x40];
        summary_tail.copy_from_slice(&slot[0x30..0x70]);
        Ok(Self {
            version,
            declared_size,
            checksum: read_u32(slot, 12),
            rtc_date_raw,
            rtc_time_raw,
            play_time_bits: read_u32(slot, 0x2C),
            summary_tail,
        })
    }

    pub fn play_time(&self) -> PlayTime {
        PlayTime {
            frames: (self.play_time_bits & 0x3F) as u8,
            seconds: ((self.play_time_bits >> 6) & 0x3F) as u8,
            minutes: ((self.play_time_bits >> 12) & 0x3F) as u8,
            hours: (self.play_time_bits >> 18) as u16,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveSlot {
    pub header: SaveHeader,
    pub payload: Vec<u8>,
}

impl SaveSlot {
    pub fn empty() -> Self {
        let payload = vec![0u8; CHECKSUM_BYTE_LEN];
        let mut slot = Self {
            header: SaveHeader {
                version: SAVE_VERSION,
                declared_size: SAVE_SLOT_SIZE_U32,
                checksum: 0,
                rtc_date_raw: [0u8; 16],
                rtc_time_raw: [0u8; 12],
                play_time_bits: 0,
                summary_tail: [0u8; 0x40],
            },
            payload,
        };
        slot.refresh_checksum();
        slot
    }

    pub fn parse(bytes: &[u8]) -> Result<Self, SaveError> {
        if bytes.len() < SAVE_SLOT_SIZE {
            return Err(SaveError::InvalidLength {
                expected: SAVE_SLOT_SIZE,
                actual: bytes.len(),
            });
        }
        let slice = &bytes[..SAVE_SLOT_SIZE];
        let header = SaveHeader::parse(slice)?;
        let actual = compute_slot_checksum(slice).ok_or(SaveError::InvalidLength {
            expected: SAVE_SLOT_SIZE,
            actual: slice.len(),
        })?;
        if actual != header.checksum {
            return Err(SaveError::ChecksumMismatch {
                expected: header.checksum,
                actual,
            });
        }
        Ok(Self {
            header,
            payload: slice[CHECKSUM_START_OFFSET..].to_vec(),
        })
    }

    pub fn refresh_checksum(&mut self) {
        let mut sum = 0u32;
        for &word in self.payload.as_chunks::<4>().0 {
            sum = sum.wrapping_add(u32::from_le_bytes(word));
        }
        self.header.checksum = sum;
    }

    pub fn to_bytes(&self) -> Result<Vec<u8>, SaveError> {
        if self.payload.len() != CHECKSUM_BYTE_LEN {
            return Err(SaveError::InvalidLength {
                expected: CHECKSUM_BYTE_LEN,
                actual: self.payload.len(),
            });
        }
        let mut out = vec![0u8; SAVE_SLOT_SIZE];
        out[0..4].copy_from_slice(&SAVE_MAGIC);
        out[4..8].copy_from_slice(&SAVE_VERSION.to_le_bytes());
        out[8..12].copy_from_slice(&SAVE_SLOT_SIZE_U32.to_le_bytes());
        out[0x10..0x20].copy_from_slice(&self.header.rtc_date_raw);
        out[0x20..0x2C].copy_from_slice(&self.header.rtc_time_raw);
        out[0x2C..0x30].copy_from_slice(&self.header.play_time_bits.to_le_bytes());
        out[0x30..0x70].copy_from_slice(&self.header.summary_tail);
        out[CHECKSUM_START_OFFSET..SAVE_SLOT_SIZE].copy_from_slice(&self.payload);
        let checksum = compute_slot_checksum(&out).ok_or(SaveError::InvalidLength {
            expected: SAVE_SLOT_SIZE,
            actual: out.len(),
        })?;
        out[12..16].copy_from_slice(&checksum.to_le_bytes());
        Ok(out)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveImage {
    raw: Vec<u8>,
}

impl SaveImage {
    pub fn blank_flash() -> Self {
        Self {
            raw: vec![0xFFu8; SAVE_FLASH_SIZE],
        }
    }

    pub fn parse(bytes: &[u8]) -> Result<Self, SaveError> {
        if bytes.len() != SAVE_FLASH_SIZE {
            return Err(SaveError::InvalidLength {
                expected: SAVE_FLASH_SIZE,
                actual: bytes.len(),
            });
        }
        Ok(Self {
            raw: bytes.to_vec(),
        })
    }

    pub fn as_bytes(&self) -> &[u8] {
        &self.raw
    }

    pub fn read_slot_at(&self, offset: usize) -> Result<SaveSlot, SaveError> {
        let end = offset
            .checked_add(SAVE_SLOT_SIZE)
            .ok_or(SaveError::SlotOutOfBounds {
                offset,
                len: self.raw.len(),
            })?;
        let slice = self
            .raw
            .get(offset..end)
            .ok_or(SaveError::SlotOutOfBounds {
                offset,
                len: self.raw.len(),
            })?;
        SaveSlot::parse(slice)
    }

    pub fn write_slot_at(&mut self, offset: usize, slot: &SaveSlot) -> Result<(), SaveError> {
        let len = self.raw.len();
        let end = offset
            .checked_add(SAVE_SLOT_SIZE)
            .ok_or(SaveError::SlotOutOfBounds { offset, len })?;
        let target = self
            .raw
            .get_mut(offset..end)
            .ok_or(SaveError::SlotOutOfBounds { offset, len })?;
        let encoded = slot.to_bytes()?;
        target.copy_from_slice(&encoded);
        Ok(())
    }

    pub fn find_valid_slots(&self) -> Vec<(usize, SaveSlot)> {
        let mut found = Vec::new();
        let mut offset = 0usize;
        while offset + SAVE_SLOT_SIZE <= self.raw.len() {
            let mut advance = FLASH_PAGE_SIZE;
            if self.raw[offset..offset + 4] == SAVE_MAGIC
                && let Ok(slot) = SaveSlot::parse(&self.raw[offset..offset + SAVE_SLOT_SIZE])
            {
                found.push((offset, slot));
                advance = SAVE_SLOT_STRIDE;
            }
            offset += advance;
        }
        found
    }
}

fn read_u32(slice: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes([
        slice[offset],
        slice[offset + 1],
        slice[offset + 2],
        slice[offset + 3],
    ])
}
