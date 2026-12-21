use alloc::vec::Vec;

use crate::error::{FormatError, read_u32_le};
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
                node_count: bounded[0x15],
                material_count: bounded[0x16],
                polygon_count: bounded[0x17],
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
