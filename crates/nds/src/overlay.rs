use alloc::vec::Vec;

use crate::error::{NdsError, read_u32_le, slice_range};
use crate::header::TableRange;
use crate::nitrofs::NitroIndex;
use crate::region::OverlayTable;

pub const OVERLAY_ENTRY_SIZE: usize = 32;
pub const MAX_OVERLAY_ENTRIES: usize = 1_024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OverlayEntry {
    pub id: u32,
    pub ram_address: u32,
    pub ram_size: u32,
    pub bss_size: u32,
    pub static_init_start: u32,
    pub static_init_end: u32,
    pub file_id: u32,
    pub flags: u32,
}

impl OverlayEntry {
    pub fn is_compressed(&self) -> bool {
        (self.flags & 0x0100_0000) != 0
    }

    pub fn compressed_size(&self) -> u32 {
        self.flags & 0x00FF_FFFF
    }
}

impl OverlayTable {
    pub(crate) fn locate(
        self,
        overlays: &[OverlayEntry],
        files: &NitroIndex,
    ) -> Result<TableRange, NdsError> {
        let outside = NdsError::InvalidRange {
            section: "overlay table",
            offset: self.ram_address as usize,
            size: self.len as usize,
        };
        let entry = overlays
            .iter()
            .find(|entry| entry.id == self.overlay && !entry.is_compressed())
            .ok_or(outside.clone())?;
        let file = files.file_range(entry.file_id as usize)?;
        let start = self.ram_address.checked_sub(entry.ram_address);
        let offset = start.and_then(|start| file.start.checked_add(start));
        let end = offset.and_then(|offset| offset.checked_add(self.len));
        match (offset, end) {
            (Some(offset), Some(end)) if end <= file.end => Ok(TableRange {
                offset,
                size: self.len,
            }),
            _ => Err(outside),
        }
    }
}

pub fn parse_overlay_table(
    rom: &[u8],
    range: TableRange,
    fat_count: usize,
) -> Result<Vec<OverlayEntry>, NdsError> {
    if range.size == 0 {
        return Ok(Vec::new());
    }
    let table = slice_range(rom, "overlay", range.offset as usize, range.size as usize)?;
    parse_overlay_entries(table, fat_count)
}

pub fn parse_overlay_entries(
    table: &[u8],
    fat_count: usize,
) -> Result<Vec<OverlayEntry>, NdsError> {
    let size = table.len();
    if !size.is_multiple_of(OVERLAY_ENTRY_SIZE) {
        return Err(NdsError::InvalidTableAlignment {
            section: "overlay",
            size,
            stride: OVERLAY_ENTRY_SIZE,
        });
    }
    let count = size / OVERLAY_ENTRY_SIZE;
    if count > MAX_OVERLAY_ENTRIES {
        return Err(NdsError::TooManyEntries {
            section: "overlay",
            count,
            max: MAX_OVERLAY_ENTRIES,
        });
    }
    let mut entries = Vec::with_capacity(count);
    for idx in 0..count {
        let base = idx * OVERLAY_ENTRY_SIZE;
        let entry = OverlayEntry {
            id: read_u32_le(table, base)?,
            ram_address: read_u32_le(table, base + 4)?,
            ram_size: read_u32_le(table, base + 8)?,
            bss_size: read_u32_le(table, base + 12)?,
            static_init_start: read_u32_le(table, base + 16)?,
            static_init_end: read_u32_le(table, base + 20)?,
            file_id: read_u32_le(table, base + 24)?,
            flags: read_u32_le(table, base + 28)?,
        };
        if (entry.file_id as usize) >= fat_count {
            return Err(NdsError::InvalidFileId {
                file_id: entry.file_id as usize,
                fat_count,
            });
        }
        entries.push(entry);
    }
    Ok(entries)
}
