use alloc::vec;
use alloc::vec::Vec;

use crate::error::{FormatError, read_u16_le, read_u32_le};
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
    let mut pixels = vec![0u8; count * 4];
    let out = pixels.as_chunks_mut::<4>().0;
    match texture.format {
        TextureFormat::Direct16 => decode_direct(tex0, texture, out)?,
        TextureFormat::Compressed4x4 => decode_compressed(tex0, texture, need(palette)?, out)?,
        TextureFormat::None => {
            return Err(FormatError::UnknownRecord {
                table: "TEX0_format",
                kind: 0,
            });
        }
        _ => decode_paletted(tex0, texture, need(palette)?, out)?,
    }
    Ok(Rgba8Image {
        width: texture.width,
        height: texture.height,
        pixels,
    })
}

fn need<'p, 'a>(palette: Option<&'p PaletteInfo<'a>>) -> Result<&'p PaletteInfo<'a>, FormatError> {
    palette.ok_or(FormatError::InvalidBlock {
        format: "TEX0_palette",
        offset: 0,
        size: 0,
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

fn palette_entry(
    tex0: &Tex0<'_>,
    palette: &PaletteInfo<'_>,
    index: usize,
) -> Result<u16, FormatError> {
    read_u16_le(tex0.palette_data(), palette.offset as usize + index * 2)
}

fn texels(data: &[u8], offset: usize, len: usize) -> Result<&[u8], FormatError> {
    data.get(offset..offset + len)
        .ok_or(FormatError::Truncated {
            expected: offset + len,
            actual: data.len(),
        })
}

fn decode_direct(
    tex0: &Tex0<'_>,
    texture: &TextureInfo<'_>,
    out: &mut [[u8; 4]],
) -> Result<(), FormatError> {
    let data = texels(
        tex0.texel_data(),
        texture.vram_offset as usize,
        out.len() * 2,
    )?;
    for (pixel, raw) in out.iter_mut().zip(data.as_chunks::<2>().0) {
        let raw = u16::from_le_bytes(*raw);
        *pixel = color(raw, if raw & 0x8000 != 0 { 31 } else { 0 });
    }
    Ok(())
}

fn decode_paletted(
    tex0: &Tex0<'_>,
    texture: &TextureInfo<'_>,
    palette: &PaletteInfo<'_>,
    out: &mut [[u8; 4]],
) -> Result<(), FormatError> {
    let (bits, alpha_bits) = match texture.format {
        TextureFormat::Color4 => (2, 0),
        TextureFormat::Color16 => (4, 0),
        TextureFormat::A3I5 => (5, 3),
        TextureFormat::A5I3 => (3, 5),
        _ => (8, 0),
    };
    let texel_bits = bits + alpha_bits;
    let len = (out.len() * texel_bits).div_ceil(8);
    let data = texels(tex0.texel_data(), texture.vram_offset as usize, len)?;
    for (idx, pixel) in out.iter_mut().enumerate() {
        let bit = idx * texel_bits;
        let raw = u16::from(data[bit / 8]) >> (bit % 8);
        let index = usize::from(raw & ((1 << bits) - 1));
        let alpha_raw = raw >> bits;
        let alpha5 = match alpha_bits {
            3 => (alpha_raw & 7) * 4 + (alpha_raw & 7) / 2,
            5 => alpha_raw & 0x1F,
            _ if texture.color0_transparent && index == 0 => 0,
            _ => 31,
        };
        *pixel = color(palette_entry(tex0, palette, index)?, alpha5);
    }
    Ok(())
}

fn decode_compressed(
    tex0: &Tex0<'_>,
    texture: &TextureInfo<'_>,
    palette: &PaletteInfo<'_>,
    out: &mut [[u8; 4]],
) -> Result<(), FormatError> {
    let width = usize::from(texture.width);
    let blocks = out.len() / 16;
    let base = texture.vram_offset as usize;
    let words = texels(tex0.compressed_texel_data(), base, blocks * 4)?;
    let indices = texels(tex0.compressed_index_data(), base / 2, blocks * 2)?;
    for block in 0..blocks {
        let word = read_u32_le(words, block * 4)?;
        let index = read_u16_le(indices, block * 2)?;
        let colors = block_colors(tex0, palette, index)?;
        let (bx, by) = ((block % (width / 4)) * 4, (block / (width / 4)) * 4);
        for texel in 0..16 {
            let pick = ((word >> (texel * 2)) & 3) as usize;
            out[(by + texel / 4) * width + bx + texel % 4] = colors[pick];
        }
    }
    Ok(())
}

fn block_colors(
    tex0: &Tex0<'_>,
    palette: &PaletteInfo<'_>,
    index: u16,
) -> Result<[[u8; 4]; 4], FormatError> {
    let first = usize::from(index & 0x3FFF) * 2;
    let mode = index >> 14;
    let c0 = palette_entry(tex0, palette, first)?;
    let c1 = palette_entry(tex0, palette, first + 1)?;
    let transparent = [0, 0, 0, 0];
    Ok(match mode {
        0 => [
            color(c0, 31),
            color(c1, 31),
            color(palette_entry(tex0, palette, first + 2)?, 31),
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
            color(palette_entry(tex0, palette, first + 2)?, 31),
            color(palette_entry(tex0, palette, first + 3)?, 31),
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
