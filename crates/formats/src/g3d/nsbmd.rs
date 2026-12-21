use alloc::vec::Vec;

use crate::error::{FormatError, read_u32_le};
use crate::g3d::gx::GxStream;
use crate::g3d::nsbtx::Tex0;
use crate::g3d::{NitroDict, NitroFile};

pub const BMD0_MAGIC: [u8; 4] = *b"BMD0";
pub const MDL0_MAGIC: [u8; 4] = *b"MDL0";
pub const TEX0_MAGIC: [u8; 4] = *b"TEX0";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModelInfo<'a> {
    pub name: &'a str,
    pub block_size: u32,
    pub node_count: u8,
    pub material_count: u8,
    pub polygon_count: u8,
    pub raw: &'a [u8],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Polygon<'a> {
    pub name: &'a str,
    pub display_list: &'a [u8],
}

impl<'a> Polygon<'a> {
    pub const fn commands(&self) -> GxStream<'a> {
        GxStream::new(self.display_list)
    }
}

impl<'a> ModelInfo<'a> {
    pub fn pos_scale(&self) -> Result<i32, FormatError> {
        read_u32_le(self.raw, 0x1C).map(u32::cast_signed)
    }

    pub fn polygons(&self) -> Result<Vec<Polygon<'a>>, FormatError> {
        let section_offset = read_u32_le(self.raw, 12)? as usize;
        let section = self
            .raw
            .get(section_offset..)
            .ok_or(FormatError::InvalidBlock {
                format: "MDL0_POLYGON",
                offset: section_offset,
                size: self.raw.len(),
            })?;
        let dict = NitroDict::parse(section, 0, "MDL0_POLYGON")?;
        dict.entries()
            .iter()
            .map(|entry| {
                let header_offset = read_u32_le(entry.data, 0)? as usize;
                polygon_at(section, header_offset, entry.name)
            })
            .collect()
    }
}

fn polygon_at<'a>(
    section: &'a [u8],
    header_offset: usize,
    name: &'a str,
) -> Result<Polygon<'a>, FormatError> {
    let invalid = |size| FormatError::InvalidBlock {
        format: "MDL0_POLYGON",
        offset: header_offset,
        size,
    };
    let header = section
        .get(header_offset..)
        .ok_or_else(|| invalid(section.len()))?;
    let list_offset = read_u32_le(header, 8)? as usize;
    let list_size = read_u32_le(header, 12)? as usize;
    let start = header_offset
        .checked_add(list_offset)
        .ok_or_else(|| invalid(list_size))?;
    let end = start
        .checked_add(list_size)
        .ok_or_else(|| invalid(list_size))?;
    let display_list = section.get(start..end).ok_or_else(|| invalid(list_size))?;
    Ok(Polygon { name, display_list })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Nsbmd<'a> {
    pub version: u16,
    models: Vec<ModelInfo<'a>>,
    textures: Option<Tex0<'a>>,
}

impl<'a> Nsbmd<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self, FormatError> {
        let nitro = NitroFile::parse(data, BMD0_MAGIC, "NSBMD")?;
        let mdl_block = nitro
            .find_block(MDL0_MAGIC)
            .ok_or(FormatError::InvalidMagic {
                expected: MDL0_MAGIC,
                actual: [0; 4],
            })?;
        let dict = NitroDict::parse(mdl_block, 8, "MDL0")?;
        let mut models = Vec::with_capacity(dict.len());
        for entry in dict.entries() {
            let offset = read_u32_le(entry.data, 0)? as usize;
            let raw = mdl_block.get(offset..).ok_or(FormatError::InvalidBlock {
                format: "MDL0",
                offset,
                size: mdl_block.len(),
            })?;
            if raw.len() < 40 {
                return Err(FormatError::Truncated {
                    expected: offset.saturating_add(40),
                    actual: mdl_block.len(),
                });
            }
            let block_size = read_u32_le(raw, 0)?;
            let block_len = block_size as usize;
            if block_len < 40 {
                return Err(FormatError::InvalidBlock {
                    format: "MDL0",
                    offset,
                    size: block_len,
                });
            }
            let bounded = raw.get(..block_len).ok_or(FormatError::InvalidBlock {
                format: "MDL0",
                offset,
                size: block_len,
            })?;
            models.push(ModelInfo {
                name: entry.name,
                block_size,
                node_count: bounded[0x17],
                material_count: bounded[0x18],
                polygon_count: bounded[0x19],
                raw: bounded,
            });
        }
        let textures = match nitro.find_block(TEX0_MAGIC) {
            Some(tex_block) => Some(Tex0::parse_block(tex_block)?),
            None => None,
        };
        Ok(Self {
            version: nitro.header.version,
            models,
            textures,
        })
    }

    pub fn models(&self) -> &[ModelInfo<'a>] {
        &self.models
    }

    pub fn textures(&self) -> Option<&Tex0<'a>> {
        self.textures.as_ref()
    }
}
