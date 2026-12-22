use alloc::vec;
use alloc::vec::Vec;

use crate::error::{FormatError, read_u16_le};
use crate::g3d::nsbtx::{PaletteInfo, Tex0, TextureFormat, TextureInfo};

pub const MAX_TEXTURE_TEXELS: usize = 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rgba8Image {
    pub width: u16,
    pub height: u16,
    pub pixels: Vec<u8>,
}

pub fn decode_texture(
    tex0: &Tex0<'_>,
    texture: &TextureInfo<'_>,
    palette: Option<&PaletteInfo<'_>>,
) -> Result<Rgba8Image, FormatError> {
    let count = usize::from(texture.width) * usize::from(texture.height);
    if count == 0 || count > MAX_TEXTURE_TEXELS {
        return Err(FormatError::InvalidBlock {
            format: "TEX0_texture",
            offset: texture.vram_offset as usize,
            size: count,
        });
    }
    let texels = Texels::locate(tex0, texture, palette, count)?;
    let mut pixels = vec![0u8; count * 4];
    let out = pixels.as_chunks_mut::<4>().0;
    match texels {
        Texels::Direct(data) => decode_direct(data, out),
        Texels::Paletted {
            data,
            layout,
            palette,
        } => decode_paletted(data, layout, palette, texture.color0_transparent, out)?,
        Texels::Compressed {
            words,
            indices,
            palette,
        } => decode_compressed(words, indices, palette, usize::from(texture.width), out)?,
    }
    Ok(Rgba8Image {
        width: texture.width,
        height: texture.height,
        pixels,
    })
}

#[derive(Debug, Clone, Copy)]
struct TexelLayout {
    color_bits: usize,
    alpha_bits: usize,
}

#[derive(Debug)]
enum Texels<'a> {
    Direct(&'a [u8]),
    Paletted {
        data: &'a [u8],
        layout: TexelLayout,
        palette: &'a [u8],
    },
    Compressed {
        words: &'a [u8],
        indices: &'a [u8],
        palette: &'a [u8],
    },
}

impl<'a> Texels<'a> {
    fn locate(
        tex0: &Tex0<'a>,
        texture: &TextureInfo<'_>,
        palette: Option<&PaletteInfo<'_>>,
        count: usize,
    ) -> Result<Self, FormatError> {
        let offset = texture.vram_offset as usize;
        let (color_bits, alpha_bits) = match texture.format {
            TextureFormat::None => {
                return Err(FormatError::UnknownRecord {
                    table: "TEX0_format",
                    kind: 0,
                });
            }
            TextureFormat::Direct16 => {
                return texels(tex0.texel_data(), offset, count * 2).map(Self::Direct);
            }
            TextureFormat::Compressed4x4 => {
                let blocks = count / 16;
                return Ok(Self::Compressed {
                    palette: palette_colors(tex0, palette)?,
                    words: texels(tex0.compressed_texel_data(), offset, blocks * 4)?,
                    indices: texels(tex0.compressed_index_data(), offset / 2, blocks * 2)?,
                });
            }
            TextureFormat::Color4 => (2, 0),
            TextureFormat::Color16 => (4, 0),
            TextureFormat::Color256 => (8, 0),
            TextureFormat::A3I5 => (5, 3),
            TextureFormat::A5I3 => (3, 5),
        };
        let len = (count * (color_bits + alpha_bits)).div_ceil(8);
        Ok(Self::Paletted {
            palette: palette_colors(tex0, palette)?,
            data: texels(tex0.texel_data(), offset, len)?,
            layout: TexelLayout {
                color_bits,
                alpha_bits,
            },
        })
    }
}

fn palette_colors<'a>(
    tex0: &Tex0<'a>,
    palette: Option<&PaletteInfo<'_>>,
) -> Result<&'a [u8], FormatError> {
    let offset = palette.map_or(0, |found| found.offset as usize);
    palette
        .and_then(|_| tex0.palette_data().get(offset..))
        .filter(|colors| colors.len() >= 2)
        .ok_or(FormatError::InvalidBlock {
            format: "TEX0_palette",
            offset,
            size: tex0.palette_data().len(),
        })
}

const fn expand5(v: u16) -> u8 {
    let v = v.to_le_bytes()[0] & 0x1F;
    (v << 3) | (v >> 2)
}

const fn color(raw: u16, alpha5: u16) -> [u8; 4] {
    [
        expand5(raw),
        expand5(raw >> 5),
        expand5(raw >> 10),
        expand5(alpha5),
    ]
}

fn texels(data: &[u8], offset: usize, len: usize) -> Result<&[u8], FormatError> {
    data.get(offset..offset + len)
        .ok_or(FormatError::Truncated {
            expected: offset + len,
            actual: data.len(),
        })
}

fn decode_direct(data: &[u8], out: &mut [[u8; 4]]) {
    for (pixel, raw) in out.iter_mut().zip(data.as_chunks::<2>().0) {
        let raw = u16::from_le_bytes(*raw);
        *pixel = color(raw, if raw & 0x8000 != 0 { 31 } else { 0 });
    }
}

fn decode_paletted(
    data: &[u8],
    layout: TexelLayout,
    palette: &[u8],
    color0_transparent: bool,
    out: &mut [[u8; 4]],
) -> Result<(), FormatError> {
    let texel_bits = layout.color_bits + layout.alpha_bits;
    for (idx, pixel) in out.iter_mut().enumerate() {
        let bit = idx * texel_bits;
        let raw = u16::from(data[bit / 8]) >> (bit % 8);
        let index = usize::from(raw & ((1 << layout.color_bits) - 1));
        let alpha_raw = raw >> layout.color_bits;
        let alpha5 = match layout.alpha_bits {
            3 => (alpha_raw & 7) * 4 + (alpha_raw & 7) / 2,
            5 => alpha_raw & 0x1F,
            _ if color0_transparent && index == 0 => 0,
            _ => 31,
        };
        *pixel = color(read_u16_le(palette, index * 2)?, alpha5);
    }
    Ok(())
}

fn decode_compressed(
    words: &[u8],
    indices: &[u8],
    palette: &[u8],
    width: usize,
    out: &mut [[u8; 4]],
) -> Result<(), FormatError> {
    let words = words.as_chunks::<4>().0;
    let indices = indices.as_chunks::<2>().0;
    for (block, (word, index)) in words.iter().zip(indices).enumerate() {
        let word = u32::from_le_bytes(*word);
        let colors = block_colors(palette, u16::from_le_bytes(*index))?;
        let (bx, by) = ((block % (width / 4)) * 4, (block / (width / 4)) * 4);
        for texel in 0..16 {
            let pick = ((word >> (texel * 2)) & 3) as usize;
            out[(by + texel / 4) * width + bx + texel % 4] = colors[pick];
        }
    }
    Ok(())
}

fn block_colors(palette: &[u8], index: u16) -> Result<[[u8; 4]; 4], FormatError> {
    let first = usize::from(index & 0x3FFF) * 4;
    let entry = |at: usize| read_u16_le(palette, first + at * 2);
    let mode = index >> 14;
    let c0 = entry(0)?;
    let c1 = entry(1)?;
    let transparent = [0, 0, 0, 0];
    Ok(match mode {
        0 => [
            color(c0, 31),
            color(c1, 31),
            color(entry(2)?, 31),
            transparent,
        ],
        1 => [
            color(c0, 31),
            color(c1, 31),
            color(mix(c0, c1, 4, 4), 31),
            transparent,
        ],
        2 => [
            color(c0, 31),
            color(c1, 31),
            color(entry(2)?, 31),
            color(entry(3)?, 31),
        ],
        _ => [
            color(c0, 31),
            color(c1, 31),
            color(mix(c0, c1, 5, 3), 31),
            color(mix(c0, c1, 3, 5), 31),
        ],
    })
}

fn mix(a: u16, b: u16, wa: u16, wb: u16) -> u16 {
    let channel = |shift: u16| (((a >> shift) & 0x1F) * wa + ((b >> shift) & 0x1F) * wb) / 8;
    channel(0) | (channel(5) << 5) | (channel(10) << 10)
}
