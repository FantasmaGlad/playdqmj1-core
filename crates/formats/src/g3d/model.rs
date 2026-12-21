use alloc::vec::Vec;

use crate::error::{FormatError, read_u16_le, read_u32_le};
use crate::g3d::NitroDict;
use crate::g3d::gx::GxStream;
use crate::g3d::name::ResourceName;
use crate::g3d::sbc::RenderStream;

pub const NODE_DICT_OFFSET: usize = 0x40;
pub const MATERIAL_MIN_LEN: usize = 44;
pub const INVERSE_BIND_LEN: usize = 84;
pub const FX_ONE: i32 = 4096;

const IDENTITY_ROTATION: [i16; 9] = [4096, 0, 0, 0, 4096, 0, 0, 0, 4096];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModelInfo<'a> {
    pub name: ResourceName<'a>,
    pub block_size: u32,
    pub node_count: u8,
    pub material_count: u8,
    pub polygon_count: u8,
    pub raw: &'a [u8],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Polygon<'a> {
    pub name: ResourceName<'a>,
    pub display_list: &'a [u8],
}

impl<'a> Polygon<'a> {
    pub const fn commands(&self) -> GxStream<'a> {
        GxStream::new(self.display_list)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Material<'a> {
    pub name: ResourceName<'a>,
    pub diffuse_ambient: u32,
    pub specular_emission: u32,
    pub polygon_attr: u32,
    pub polygon_attr_mask: u32,
    pub tex_image_param: u32,
    pub tex_image_param_mask: u32,
    pub palette_base: u16,
    pub flags: u16,
    pub width: u16,
    pub height: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MaterialBinding<'a> {
    pub name: ResourceName<'a>,
    pub materials: &'a [u8],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MaterialSet<'a> {
    pub materials: Vec<Material<'a>>,
    pub textures: Vec<MaterialBinding<'a>>,
    pub palettes: Vec<MaterialBinding<'a>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Node<'a> {
    pub name: ResourceName<'a>,
    pub translation: [i32; 3],
    pub rotation: [i16; 9],
    pub scale: [i32; 3],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InverseBind {
    pub position: [i32; 12],
    pub normal: [i32; 9],
}

impl<'a> ModelInfo<'a> {
    pub fn pos_scale(&self) -> Result<i32, FormatError> {
        read_u32_le(self.raw, 0x1C).map(u32::cast_signed)
    }

    pub fn render_commands(&self) -> Result<RenderStream<'a>, FormatError> {
        let start = read_u32_le(self.raw, 0x04)? as usize;
        let end = read_u32_le(self.raw, 0x08)? as usize;
        let bytes = self.raw.get(start..end).ok_or(FormatError::InvalidBlock {
            format: "MDL0_SBC",
            offset: start,
            size: end.saturating_sub(start),
        })?;
        Ok(RenderStream::new(bytes))
    }

    pub fn polygons(&self) -> Result<Vec<Polygon<'a>>, FormatError> {
        let section = self.section(0x0C, "MDL0_POLYGON")?;
        let dict = NitroDict::parse(section, 0, "MDL0_POLYGON")?;
        dict.entries()
            .iter()
            .map(|entry| {
                let header_offset = read_u32_le(entry.data, 0)? as usize;
                polygon_at(section, header_offset, entry.name)
            })
            .collect()
    }

    pub fn materials(&self) -> Result<MaterialSet<'a>, FormatError> {
        let section = self.section(0x08, "MDL0_MATERIAL")?;
        let dict = NitroDict::parse(section, 4, "MDL0_MATERIAL")?;
        let materials = dict
            .entries()
            .iter()
            .map(|entry| material_at(section, read_u32_le(entry.data, 0)? as usize, entry.name))
            .collect::<Result<Vec<_>, _>>()?;
        let textures = bindings(section, 0, materials.len())?;
        let palettes = bindings(section, 2, materials.len())?;
        Ok(MaterialSet {
            materials,
            textures,
            palettes,
        })
    }

    pub fn nodes(&self) -> Result<Vec<Node<'a>>, FormatError> {
        let base = self
            .raw
            .get(NODE_DICT_OFFSET..)
            .ok_or(FormatError::Truncated {
                expected: NODE_DICT_OFFSET,
                actual: self.raw.len(),
            })?;
        let dict = NitroDict::parse(base, 0, "MDL0_NODE")?;
        dict.entries()
            .iter()
            .map(|entry| node_at(base, read_u32_le(entry.data, 0)? as usize, entry.name))
            .collect()
    }

    pub fn inverse_binds(&self) -> Result<Vec<InverseBind>, FormatError> {
        let section = self.section(0x10, "MDL0_INVERSE_BIND")?;
        let expected = usize::from(self.node_count) * INVERSE_BIND_LEN;
        if !section.is_empty() && section.len() != expected {
            return Err(FormatError::InvalidLength {
                table: "MDL0_INVERSE_BIND",
                expected,
                actual: section.len(),
            });
        }
        section
            .as_chunks::<INVERSE_BIND_LEN>()
            .0
            .iter()
            .map(|entry| {
                Ok(InverseBind {
                    position: fixed_words(entry, 0)?,
                    normal: fixed_words(entry, 48)?,
                })
            })
            .collect()
    }

    fn section(&self, header_offset: usize, format: &'static str) -> Result<&'a [u8], FormatError> {
        let offset = read_u32_le(self.raw, header_offset)? as usize;
        self.raw.get(offset..).ok_or(FormatError::InvalidBlock {
            format,
            offset,
            size: self.raw.len(),
        })
    }
}

fn polygon_at<'a>(
    section: &'a [u8],
    header_offset: usize,
    name: ResourceName<'a>,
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

fn material_at<'a>(
    section: &[u8],
    offset: usize,
    name: ResourceName<'a>,
) -> Result<Material<'a>, FormatError> {
    let record = section.get(offset..).ok_or(FormatError::InvalidBlock {
        format: "MDL0_MATERIAL",
        offset,
        size: section.len(),
    })?;
    let size = usize::from(read_u16_le(record, 2)?);
    if size < MATERIAL_MIN_LEN || record.len() < size {
        return Err(FormatError::InvalidBlock {
            format: "MDL0_MATERIAL",
            offset,
            size,
        });
    }
    Ok(Material {
        name,
        diffuse_ambient: read_u32_le(record, 0x04)?,
        specular_emission: read_u32_le(record, 0x08)?,
        polygon_attr: read_u32_le(record, 0x0C)?,
        polygon_attr_mask: read_u32_le(record, 0x10)?,
        tex_image_param: read_u32_le(record, 0x14)?,
        tex_image_param_mask: read_u32_le(record, 0x18)?,
        palette_base: read_u16_le(record, 0x1C)?,
        flags: read_u16_le(record, 0x1E)?,
        width: read_u16_le(record, 0x20)?,
        height: read_u16_le(record, 0x22)?,
    })
}

fn bindings(
    section: &[u8],
    dict_pointer: usize,
    material_count: usize,
) -> Result<Vec<MaterialBinding<'_>>, FormatError> {
    let dict_offset = usize::from(read_u16_le(section, dict_pointer)?);
    let dict = NitroDict::parse(section, dict_offset, "MDL0_BINDING")?;
    dict.entries()
        .iter()
        .map(|entry| {
            let offset = usize::from(read_u16_le(entry.data, 0)?);
            let count = usize::from(*entry.data.get(2).ok_or(FormatError::Truncated {
                expected: 3,
                actual: entry.data.len(),
            })?);
            let materials =
                section
                    .get(offset..offset + count)
                    .ok_or(FormatError::InvalidBlock {
                        format: "MDL0_BINDING",
                        offset,
                        size: count,
                    })?;
            if let Some(&bad) = materials
                .iter()
                .find(|&&m| usize::from(m) >= material_count)
            {
                return Err(FormatError::InvalidRecordCount {
                    table: "MDL0_BINDING",
                    declared: usize::from(bad),
                    actual: material_count,
                });
            }
            Ok(MaterialBinding {
                name: entry.name,
                materials,
            })
        })
        .collect()
}

fn node_at<'a>(
    base: &[u8],
    offset: usize,
    name: ResourceName<'a>,
) -> Result<Node<'a>, FormatError> {
    let flag = read_u16_le(base, offset)?;
    let mut cursor = offset + 4;
    let mut translation = [0; 3];
    if flag & 0x0001 == 0 {
        translation = fixed_words(base, cursor)?;
        cursor += 12;
    }
    let mut rotation = IDENTITY_ROTATION;
    if flag & 0x0002 == 0 {
        let columns = if flag & 0x0008 != 0 {
            let a = read_i16(base, cursor)?;
            let b = read_i16(base, cursor + 2)?;
            cursor += 4;
            pivot_columns(flag, a, b).ok_or(FormatError::InvalidBlock {
                format: "MDL0_NODE",
                offset,
                size: usize::from(flag),
            })?
        } else {
            let mut stored = [read_i16(base, offset + 2)?; 9];
            for (idx, slot) in stored.iter_mut().enumerate().skip(1) {
                *slot = read_i16(base, cursor + (idx - 1) * 2)?;
            }
            cursor += 16;
            stored
        };
        rotation = transpose(columns);
    }
    let scale = if flag & 0x0004 == 0 {
        fixed_words(base, cursor)?
    } else {
        [FX_ONE; 3]
    };
    Ok(Node {
        name,
        translation,
        rotation,
        scale,
    })
}

fn pivot_columns(flag: u16, a: i16, b: i16) -> Option<[i16; 9]> {
    let one: i16 = if flag & 0x0100 == 0 { 4096 } else { -4096 };
    let c = if flag & 0x0200 == 0 {
        b
    } else {
        b.wrapping_neg()
    };
    let d = if flag & 0x0400 == 0 {
        a
    } else {
        a.wrapping_neg()
    };
    Some(match (flag >> 4) & 0x0F {
        0 => [one, 0, 0, 0, a, b, 0, c, d],
        1 => [0, one, 0, a, 0, b, c, 0, d],
        2 => [0, 0, one, a, b, 0, c, d, 0],
        3 => [0, a, b, one, 0, 0, 0, c, d],
        4 => [a, 0, b, 0, one, 0, c, 0, d],
        5 => [a, b, 0, 0, 0, one, c, d, 0],
        6 => [0, a, b, 0, c, d, one, 0, 0],
        7 => [a, 0, b, c, 0, d, 0, one, 0],
        8 => [a, b, 0, c, d, 0, 0, 0, one],
        _ => return None,
    })
}

const fn transpose(m: [i16; 9]) -> [i16; 9] {
    [m[0], m[3], m[6], m[1], m[4], m[7], m[2], m[5], m[8]]
}

fn read_i16(data: &[u8], offset: usize) -> Result<i16, FormatError> {
    read_u16_le(data, offset).map(u16::cast_signed)
}

fn fixed_words<const N: usize>(data: &[u8], offset: usize) -> Result<[i32; N], FormatError> {
    let mut out = [0; N];
    for (idx, slot) in out.iter_mut().enumerate() {
        *slot = read_u32_le(data, offset + idx * 4)?.cast_signed();
    }
    Ok(out)
}
