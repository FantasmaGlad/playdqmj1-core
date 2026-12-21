use alloc::vec::Vec;

use crate::error::{FormatError, check_magic, read_u16_le, read_u32_le};
use crate::g3d::{NitroDict, NitroFile};

pub const BTX0_MAGIC: [u8; 4] = *b"BTX0";
pub const TEX0_MAGIC: [u8; 4] = *b"TEX0";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextureFormat {
    None,
    A3I5,
    Color4,
    Color16,
    Color256,
    Compressed4x4,
    A5I3,
    Direct16,
}

impl TextureFormat {
    pub fn from_raw(value: u8) -> Self {
        match value & 7 {
            1 => Self::A3I5,
            2 => Self::Color4,
            3 => Self::Color16,
            4 => Self::Color256,
            5 => Self::Compressed4x4,
            6 => Self::A5I3,
            7 => Self::Direct16,
            _ => Self::None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextureInfo<'a> {
    pub name: &'a str,
    pub vram_offset: u32,
    pub width: u16,
    pub height: u16,
    pub format: TextureFormat,
    pub color0_transparent: bool,
    pub flags: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PaletteInfo<'a> {
    pub name: &'a str,
    pub offset: u32,
    pub color4_flag: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tex0<'a> {
    textures: Vec<TextureInfo<'a>>,
    palettes: Vec<PaletteInfo<'a>>,
    texel_data: &'a [u8],
    compressed_texel_data: &'a [u8],
    compressed_index_data: &'a [u8],
    palette_data: &'a [u8],
}

impl<'a> Tex0<'a> {
    pub fn parse_block(block: &'a [u8]) -> Result<Self, FormatError> {
        check_magic(block, TEX0_MAGIC)?;
        if block.len() < 0x3C {
            return Err(FormatError::Truncated {
                expected: 0x3C,
                actual: block.len(),
            });
        }
        let tex_data_size = usize::from(read_u16_le(block, 0x0C)?) << 3;
        let tex_dict_off = usize::from(read_u16_le(block, 0x0E)?);
        let tex_data_off = read_u32_le(block, 0x14)? as usize;

        let pal_data_size = usize::from(read_u16_le(block, 0x30)?) << 3;
        let pal_dict_off = usize::from(read_u16_le(block, 0x34)?);
        let pal_data_off = read_u32_le(block, 0x38)? as usize;

        let compressed_size = usize::from(read_u16_le(block, 0x1C)?) << 3;
        let compressed_off = read_u32_le(block, 0x24)? as usize;
        let compressed_index_off = read_u32_le(block, 0x28)? as usize;

        let texel_data = slice_sub(block, "TEX0_texels", tex_data_off, tex_data_size)?;
        let compressed_texel_data = slice_sub(block, "TEX0_4x4", compressed_off, compressed_size)?;
        let compressed_index_data = slice_sub(
            block,
            "TEX0_4x4_index",
            compressed_index_off,
            compressed_size / 2,
        )?;
        let palette_data = slice_sub(block, "TEX0_palettes", pal_data_off, pal_data_size)?;

        let textures = parse_textures(block, tex_dict_off)?;
        let palettes = parse_palettes(block, pal_dict_off)?;

        Ok(Self {
            textures,
            palettes,
            texel_data,
            compressed_texel_data,
            compressed_index_data,
            palette_data,
        })
    }

    pub fn textures(&self) -> &[TextureInfo<'a>] {
        &self.textures
    }

    pub fn palettes(&self) -> &[PaletteInfo<'a>] {
        &self.palettes
    }

    pub fn texel_data(&self) -> &'a [u8] {
        self.texel_data
    }

    pub fn compressed_texel_data(&self) -> &'a [u8] {
        self.compressed_texel_data
    }

    pub fn compressed_index_data(&self) -> &'a [u8] {
        self.compressed_index_data
    }

    pub fn palette(&self, name: &str) -> Option<&PaletteInfo<'a>> {
        self.palettes.iter().find(|p| p.name == name)
    }

    pub fn texture(&self, name: &str) -> Option<&TextureInfo<'a>> {
        self.textures.iter().find(|t| t.name == name)
    }

    pub fn palette_data(&self) -> &'a [u8] {
        self.palette_data
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Nsbtx<'a> {
    pub version: u16,
    pub tex0: Tex0<'a>,
}

impl<'a> Nsbtx<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self, FormatError> {
        let nitro = NitroFile::parse(data, BTX0_MAGIC, "NSBTX")?;
        let tex_block = nitro
            .find_block(TEX0_MAGIC)
            .ok_or(FormatError::InvalidMagic {
                expected: TEX0_MAGIC,
                actual: [0; 4],
            })?;
        Ok(Self {
            version: nitro.header.version,
            tex0: Tex0::parse_block(tex_block)?,
        })
    }
}

fn parse_textures(block: &[u8], dict_offset: usize) -> Result<Vec<TextureInfo<'_>>, FormatError> {
    let dict = NitroDict::parse(block, dict_offset, "TEX0_tex")?;
    dict.entries()
        .iter()
        .map(|entry| {
            let param = read_u32_le(entry.data, 0)?;
            let s_shift = (param >> 20) & 7;
            let t_shift = (param >> 23) & 7;
            Ok(TextureInfo {
                name: entry.name,
                vram_offset: (param & 0xFFFF) << 3,
                width: 8u16.checked_shl(s_shift).unwrap_or(0),
                height: 8u16.checked_shl(t_shift).unwrap_or(0),
                format: TextureFormat::from_raw(((param >> 26) & 7) as u8),
                color0_transparent: ((param >> 29) & 1) != 0,
                flags: param,
            })
        })
        .collect()
}

fn parse_palettes(block: &[u8], dict_offset: usize) -> Result<Vec<PaletteInfo<'_>>, FormatError> {
    let dict = NitroDict::parse(block, dict_offset, "TEX0_pal")?;
    dict.entries()
        .iter()
        .map(|entry| {
            Ok(PaletteInfo {
                name: entry.name,
                offset: u32::from(read_u16_le(entry.data, 0)?) << 3,
                color4_flag: (read_u16_le(entry.data, 2)? & 1) != 0,
            })
        })
        .collect()
}

fn slice_sub<'a>(
    block: &'a [u8],
    format: &'static str,
    offset: usize,
    size: usize,
) -> Result<&'a [u8], FormatError> {
    if size == 0 {
        return Ok(&[]);
    }
    let end = offset.checked_add(size).ok_or(FormatError::InvalidBlock {
        format,
        offset,
        size,
    })?;
    block.get(offset..end).ok_or(FormatError::InvalidBlock {
        format,
        offset,
        size,
    })
}
