use alloc::vec::Vec;

use crate::error::{FormatError, read_u32_le};
pub use crate::g3d::model::ModelInfo;
use crate::g3d::nsbtx::{TEX0_MAGIC, Tex0};
use crate::g3d::{DictEntry, NitroDict, NitroFile};

pub const BMD0_MAGIC: [u8; 4] = *b"BMD0";
pub const MDL0_MAGIC: [u8; 4] = *b"MDL0";
const MODEL_HEADER_LEN: usize = 40;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Nsbmd<'a> {
    pub version: u16,
    models: Vec<ModelInfo<'a>>,
    textures: Option<Tex0<'a>>,
}

impl<'a> Nsbmd<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self, FormatError> {
        let nitro = NitroFile::parse(data, BMD0_MAGIC, "NSBMD")?;
        let mdl_block = nitro.require_block(MDL0_MAGIC, "NSBMD")?;
        let dict = NitroDict::parse(mdl_block, 8, "MDL0")?;
        let models = dict
            .entries()
            .iter()
            .map(|entry| model_at(mdl_block, entry))
            .collect::<Result<_, _>>()?;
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

fn model_at<'a>(block: &'a [u8], entry: &DictEntry<'a>) -> Result<ModelInfo<'a>, FormatError> {
    let offset = read_u32_le(entry.data, 0)? as usize;
    let invalid = |size| FormatError::InvalidBlock {
        format: "MDL0",
        offset,
        size,
    };
    let tail = block.get(offset..).ok_or_else(|| invalid(block.len()))?;
    if tail.len() < MODEL_HEADER_LEN {
        return Err(FormatError::Truncated {
            expected: offset.saturating_add(MODEL_HEADER_LEN),
            actual: block.len(),
        });
    }
    let block_size = read_u32_le(tail, 0)?;
    let size = block_size as usize;
    let raw = tail
        .get(..size)
        .filter(|raw| raw.len() >= MODEL_HEADER_LEN)
        .ok_or_else(|| invalid(size))?;
    Ok(ModelInfo {
        name: entry.name,
        block_size,
        node_count: raw[0x17],
        material_count: raw[0x18],
        polygon_count: raw[0x19],
        raw,
    })
}
