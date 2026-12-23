use alloc::vec::Vec;

use crate::error::{NdsError, slice_range};
use crate::header::{BinarySection, Header, MIN_HEADER_LEN, TableRange};
use crate::nitrofs::{FatEntry, NitroEntry, NitroIndex};
use crate::overlay::{OverlayEntry, parse_overlay_entries};
use crate::region::{OverlayTable, RegionProfile};

pub const HEADER_READ_LEN: usize = MIN_HEADER_LEN;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RomLayout {
    pub fnt: TableRange,
    pub fat: TableRange,
    pub arm9_overlay: TableRange,
    pub arm7_overlay: TableRange,
}

impl RomLayout {
    pub fn of(header: &Header) -> Self {
        Self {
            fnt: header.fnt,
            fat: header.fat,
            arm9_overlay: header.arm9_overlay,
            arm7_overlay: header.arm7_overlay,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct RomTables<'t> {
    pub fnt: &'t [u8],
    pub fat: &'t [u8],
    pub arm9_overlay: &'t [u8],
    pub arm7_overlay: &'t [u8],
}

impl<'t> RomTables<'t> {
    pub fn slice(data: &'t [u8], layout: &RomLayout) -> Result<Self, NdsError> {
        Ok(Self {
            fnt: table(data, "fnt", layout.fnt)?,
            fat: table(data, "fat", layout.fat)?,
            arm9_overlay: table(data, "overlay", layout.arm9_overlay)?,
            arm7_overlay: table(data, "overlay", layout.arm7_overlay)?,
        })
    }
}

fn table<'t>(
    data: &'t [u8],
    section: &'static str,
    range: TableRange,
) -> Result<&'t [u8], NdsError> {
    if range.size == 0 {
        return Ok(&[]);
    }
    slice_range(data, section, range.offset as usize, range.size as usize)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RomIndex {
    pub(crate) header: Header,
    pub(crate) profile: &'static RegionProfile,
    pub(crate) nitro: NitroIndex,
    pub(crate) arm9_overlays: Vec<OverlayEntry>,
    pub(crate) arm7_overlays: Vec<OverlayEntry>,
    pub(crate) rom_len: usize,
}

impl RomIndex {
    pub fn parse(data: &[u8]) -> Result<Self, NdsError> {
        let header = Header::parse(data)?;
        let tables = RomTables::slice(data, &RomLayout::of(&header))?;
        Self::from_tables(header, &tables, data.len())
    }

    pub fn from_tables(
        header: Header,
        tables: &RomTables<'_>,
        rom_len: usize,
    ) -> Result<Self, NdsError> {
        let profile = RegionProfile::from_game_code(header.game_code)?;
        let nitro = NitroIndex::from_tables(tables.fnt, tables.fat, rom_len)?;
        let fat_count = nitro.fat().len();
        let arm9_overlays = parse_overlay_entries(tables.arm9_overlay, fat_count)?;
        let arm7_overlays = parse_overlay_entries(tables.arm7_overlay, fat_count)?;
        check_section("arm9", header.arm9, rom_len)?;
        check_section("arm7", header.arm7, rom_len)?;
        Ok(Self {
            header,
            profile,
            nitro,
            arm9_overlays,
            arm7_overlays,
            rom_len,
        })
    }

    pub fn header(&self) -> &Header {
        &self.header
    }

    pub fn profile(&self) -> &'static RegionProfile {
        self.profile
    }

    pub fn nitro(&self) -> &NitroIndex {
        &self.nitro
    }

    pub fn entries(&self) -> &[NitroEntry] {
        self.nitro.entries()
    }

    pub fn entry_by_path(&self, path: &str) -> Option<&NitroEntry> {
        self.nitro.entry_by_path(path)
    }

    pub fn file_range(&self, file_id: usize) -> Result<FatEntry, NdsError> {
        self.nitro.file_range(file_id)
    }

    pub fn overlay_table(&self, table: OverlayTable) -> Result<TableRange, NdsError> {
        table.locate(&self.arm9_overlays, &self.nitro)
    }

    pub fn arm9_overlays(&self) -> &[OverlayEntry] {
        &self.arm9_overlays
    }

    pub fn arm7_overlays(&self) -> &[OverlayEntry] {
        &self.arm7_overlays
    }

    pub fn rom_len(&self) -> usize {
        self.rom_len
    }
}

fn check_section(
    section: &'static str,
    binary: BinarySection,
    rom_len: usize,
) -> Result<(), NdsError> {
    let offset = binary.rom_offset as usize;
    let size = binary.size as usize;
    match offset.checked_add(size) {
        Some(end) if end <= rom_len => Ok(()),
        _ => Err(NdsError::InvalidRange {
            section,
            offset,
            size,
        }),
    }
}
