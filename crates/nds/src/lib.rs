#![no_std]

extern crate alloc;

pub mod banner;
pub mod crc16;
pub mod error;
pub mod fpk;
pub mod header;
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
pub use nitrofs::{FatEntry, NitroEntry, NitroFs};
pub use overlay::{OverlayEntry, parse_overlay_table};
pub use pack::SubPack;
pub use region::{Language, REGION_PROFILES, Region, RegionProfile};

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
        let header = Header::parse(data)?;
        let profile = RegionProfile::from_game_code(header.game_code)?;
        let nitrofs = NitroFs::parse(data, header.fnt, header.fat)?;
        let fat_count = nitrofs.fat().len();
        let arm9_overlays = parse_overlay_table(data, header.arm9_overlay, fat_count)?;
        let arm7_overlays = parse_overlay_table(data, header.arm7_overlay, fat_count)?;
        let _ = slice_range(
            data,
            "arm9",
            header.arm9.rom_offset as usize,
            header.arm9.size as usize,
        )?;
        let _ = slice_range(
            data,
            "arm7",
            header.arm7.rom_offset as usize,
            header.arm7.size as usize,
        )?;
        Ok(Self {
            data,
            header,
            profile,
            nitrofs,
            arm9_overlays,
            arm7_overlays,
        })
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
