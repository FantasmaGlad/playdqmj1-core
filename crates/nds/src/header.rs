use crate::crc16::nds_crc16;
use crate::error::{NdsError, read_u16_le, read_u32_le};
use crate::region::Arm9Table;

pub const MIN_HEADER_LEN: usize = 0x200;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BinarySection {
    pub rom_offset: u32,
    pub entry_address: u32,
    pub ram_address: u32,
    pub size: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TableRange {
    pub offset: u32,
    pub size: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Header {
    pub title: [u8; 12],
    pub game_code: [u8; 4],
    pub maker_code: [u8; 2],
    pub unit_code: u8,
    pub device_capacity: u8,
    pub rom_version: u8,
    pub arm9: BinarySection,
    pub arm7: BinarySection,
    pub fnt: TableRange,
    pub fat: TableRange,
    pub arm9_overlay: TableRange,
    pub arm7_overlay: TableRange,
    pub icon_banner_offset: u32,
    pub used_rom_size: u32,
    pub header_size: u32,
    pub logo_crc16: u16,
    pub header_crc16: u16,
}

impl Header {
    pub fn parse(data: &[u8]) -> Result<Self, NdsError> {
        if data.len() < MIN_HEADER_LEN {
            return Err(NdsError::Truncated {
                expected: MIN_HEADER_LEN,
                actual: data.len(),
            });
        }
        let logo_crc16 = read_u16_le(data, 0x15C)?;
        let actual_logo_crc = nds_crc16(&data[0x0C0..0x15C]);
        if actual_logo_crc != logo_crc16 {
            return Err(NdsError::InvalidLogoCrc {
                expected: logo_crc16,
                actual: actual_logo_crc,
            });
        }
        let header_crc16 = read_u16_le(data, 0x15E)?;
        let actual_header_crc = nds_crc16(&data[0x000..0x15E]);
        if actual_header_crc != header_crc16 {
            return Err(NdsError::InvalidHeaderCrc {
                expected: header_crc16,
                actual: actual_header_crc,
            });
        }
        Self::decode_verified(data, logo_crc16, header_crc16)
    }

    fn decode_verified(data: &[u8], logo_crc16: u16, header_crc16: u16) -> Result<Self, NdsError> {
        let mut title = [0u8; 12];
        title.copy_from_slice(&data[0x000..0x00C]);
        let mut game_code = [0u8; 4];
        game_code.copy_from_slice(&data[0x00C..0x010]);
        let mut maker_code = [0u8; 2];
        maker_code.copy_from_slice(&data[0x010..0x012]);
        Ok(Self {
            title,
            game_code,
            maker_code,
            unit_code: data[0x012],
            device_capacity: data[0x014],
            rom_version: data[0x01E],
            arm9: parse_binary_section(data, 0x020)?,
            arm7: parse_binary_section(data, 0x030)?,
            fnt: parse_table_range(data, 0x040)?,
            fat: parse_table_range(data, 0x048)?,
            arm9_overlay: parse_table_range(data, 0x050)?,
            arm7_overlay: parse_table_range(data, 0x058)?,
            icon_banner_offset: read_u32_le(data, 0x068)?,
            used_rom_size: read_u32_le(data, 0x080)?,
            header_size: read_u32_le(data, 0x084)?,
            logo_crc16,
            header_crc16,
        })
    }

    pub fn title_str(&self) -> &str {
        let end = self
            .title
            .iter()
            .position(|&b| b == 0)
            .unwrap_or(self.title.len());
        core::str::from_utf8(&self.title[..end]).unwrap_or("")
    }

    pub fn game_code_str(&self) -> &str {
        core::str::from_utf8(&self.game_code).unwrap_or("")
    }

    pub fn arm9_table(&self, table: Arm9Table) -> Result<TableRange, NdsError> {
        let start = table.ram_address.checked_sub(self.arm9.ram_address);
        let end = start.and_then(|start| start.checked_add(table.len));
        let offset = start.and_then(|start| self.arm9.rom_offset.checked_add(start));
        match (offset, end) {
            (Some(offset), Some(end)) if end <= self.arm9.size => Ok(TableRange {
                offset,
                size: table.len,
            }),
            _ => Err(NdsError::InvalidRange {
                section: "arm9 table",
                offset: table.ram_address as usize,
                size: table.len as usize,
            }),
        }
    }

    pub fn capacity_bytes(&self) -> Option<u64> {
        let shift = u32::from(self.device_capacity);
        if shift > 20 {
            return None;
        }
        Some(131_072u64 << shift)
    }
}

fn parse_binary_section(data: &[u8], offset: usize) -> Result<BinarySection, NdsError> {
    Ok(BinarySection {
        rom_offset: read_u32_le(data, offset)?,
        entry_address: read_u32_le(data, offset + 4)?,
        ram_address: read_u32_le(data, offset + 8)?,
        size: read_u32_le(data, offset + 12)?,
    })
}

fn parse_table_range(data: &[u8], offset: usize) -> Result<TableRange, NdsError> {
    Ok(TableRange {
        offset: read_u32_le(data, offset)?,
        size: read_u32_le(data, offset + 4)?,
    })
}
