#![no_std]

extern crate alloc;

pub mod banner;
pub mod crc16;
pub mod digest;
pub mod error;
pub mod fpk;
pub mod header;
pub mod index;
pub mod nitrofs;
pub mod overlay;
pub mod pack;
pub mod region;

use alloc::vec::Vec;

pub use banner::Banner;
pub use crc16::nds_crc16;
pub use error::NdsError;
pub use fpk::{FpkArchive, FpkEntry};
pub use header::{BinarySection, Header, TableRange};
pub use index::{HEADER_READ_LEN, RomIndex, RomLayout, RomTables};
pub use nitrofs::{FatEntry, NitroEntry, NitroFs, NitroIndex};
pub use overlay::{OverlayEntry, parse_overlay_entries, parse_overlay_table};
pub use pack::SubPack;
pub use region::{
    Arm9Table, BattleTables, Language, OverlayTable, REGION_PROFILES, Region, RegionProfile,
    TextTables,
};

use crate::error::slice_range;

#[derive(Debug, Clone)]
pub struct Rom<'a> {
    data: &'a [u8],
    header: Header,
    profile: &'static RegionProfile,
    nitrofs: NitroFs<'a>,
    arm9_overlays: Vec<OverlayEntry>,
    arm7_overlays: Vec<OverlayEntry>,
}

impl<'a> Rom<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self, NdsError> {
        RomIndex::parse(data).and_then(|index| Self::with_index(data, index))
    }

    pub fn with_index(data: &'a [u8], index: RomIndex) -> Result<Self, NdsError> {
        if data.len() != index.rom_len {
            return Err(NdsError::Truncated {
                expected: index.rom_len,
                actual: data.len(),
            });
        }
        Ok(Self {
            data,
            header: index.header,
            profile: index.profile,
            nitrofs: NitroFs::with_index(data, index.nitro),
            arm9_overlays: index.arm9_overlays,
            arm7_overlays: index.arm7_overlays,
        })
    }

    pub fn into_index(self) -> RomIndex {
        RomIndex {
            rom_len: self.data.len(),
            header: self.header,
            profile: self.profile,
            nitro: self.nitrofs.into_index(),
            arm9_overlays: self.arm9_overlays,
            arm7_overlays: self.arm7_overlays,
        }
    }

    pub fn header(&self) -> &Header {
        &self.header
    }

    pub fn profile(&self) -> &'static RegionProfile {
        self.profile
    }

    pub fn nitrofs(&self) -> &NitroFs<'a> {
        &self.nitrofs
    }

    pub fn arm9(&self) -> Result<&'a [u8], NdsError> {
        slice_range(
            self.data,
            "arm9",
            self.header.arm9.rom_offset as usize,
            self.header.arm9.size as usize,
        )
    }

    pub fn arm9_table(&self, table: Arm9Table) -> Result<&'a [u8], NdsError> {
        let range = self.header.arm9_table(table)?;
        slice_range(
            self.data,
            "arm9 table",
            range.offset as usize,
            range.size as usize,
        )
    }

    pub fn arm7(&self) -> Result<&'a [u8], NdsError> {
        slice_range(
            self.data,
            "arm7",
            self.header.arm7.rom_offset as usize,
            self.header.arm7.size as usize,
        )
    }

    pub fn arm9_overlays(&self) -> &[OverlayEntry] {
        &self.arm9_overlays
    }

    pub fn arm7_overlays(&self) -> &[OverlayEntry] {
        &self.arm7_overlays
    }

    pub fn overlay_table(&self, table: OverlayTable) -> Result<&'a [u8], NdsError> {
        let range = table.locate(&self.arm9_overlays, self.nitrofs.index())?;
        slice_range(
            self.data,
            "overlay table",
            range.offset as usize,
            range.size as usize,
        )
    }

    pub fn overlay_bytes(&self, entry: &OverlayEntry) -> Result<&'a [u8], NdsError> {
        self.nitrofs.file_by_id(entry.file_id as usize)
    }

    pub fn banner(&self) -> Result<Option<Banner>, NdsError> {
        if self.header.icon_banner_offset == 0 {
            return Ok(None);
        }
        Banner::parse(self.data, self.header.icon_banner_offset).map(Some)
    }
}
