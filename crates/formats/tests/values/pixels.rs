use playdqmj1_formats::g3d::name::ResourceName;
use playdqmj1_formats::g3d::nsbtx::{PaletteInfo, Tex0, TextureFormat, TextureInfo};
use playdqmj1_formats::g3d::texture::decode_texture;

use crate::Fault;
use crate::blocks::{half, word};

type Rgb = [u8; 3];

const HEADER_LEN: usize = 0x44;
const PADDING: usize = 8;

const RED: Rgb = [255, 0, 0];
const GREEN: Rgb = [0, 255, 0];
const BLUE: Rgb = [0, 0, 255];
const DUSK: Rgb = [66, 132, 33];
const PALETTE: [u16; 8] = [
    0x001F, 0x03E0, 0x7C00, 0x1208, 0x1208, 0x7C00, 0x03E0, 0x001F,
];

struct Source<'a> {
    texels: &'a [u8],
    words: &'a [u8],
    indices: &'a [u8],
}

fn halves(values: &[u16]) -> Vec<u8> {
    values
        .iter()
        .flat_map(|value| value.to_le_bytes())
        .collect()
}

fn padded(data: &[u8], padding: usize, unit: usize) -> Vec<u8> {
    let mut out = vec![0xA5; padding];
    out.extend(data);
    out.resize(out.len().next_multiple_of(unit), 0xA5);
    out
}

fn tex0(source: &Source<'_>) -> Result<Vec<u8>, Fault> {
    let texels = padded(source.texels, PADDING, 8);
    let words = padded(source.words, PADDING, 8);
    let indices = padded(source.indices, PADDING / 2, 4);
    let palette = padded(&halves(&PALETTE), PADDING, 8);
    let mut block = vec![0; HEADER_LEN];
    block[..4].copy_from_slice(b"TEX0");
    for (size_at, offset_at, data) in [
        (0x0C, 0x14, &texels),
        (0x1C, 0x24, &words),
        (0x30, 0x38, &palette),
    ] {
        let start = word(block.len())?;
        block[size_at..size_at + 2].copy_from_slice(&half(data.len() / 8)?);
        block[offset_at..offset_at + 4].copy_from_slice(&start);
        block.extend(data);
    }
    let start = word(block.len())?;
    block[0x28..0x2C].copy_from_slice(&start);
    block.extend(indices);
    block[0x0E] = 0x3C;
    block[0x34] = 0x3C;
    Ok(block)
}

fn decode(
    format: TextureFormat,
    size: (u16, u16),
    color0_transparent: bool,
    source: &Source<'_>,
) -> Result<Vec<[u8; 4]>, Fault> {
    let block = tex0(source)?;
    let name = ResourceName::from_padded(b"tile");
    let texture = TextureInfo {
        name,
        vram_offset: u32::try_from(PADDING)?,
        width: size.0,
        height: size.1,
        format,
        color0_transparent,
        flags: 0,
    };
    let palette = PaletteInfo {
        name,
        offset: u32::try_from(PADDING)?,
        color4_flag: false,
    };
    let image = decode_texture(&Tex0::parse_block(&block)?, &texture, Some(&palette))?;
    assert_eq!((image.width, image.height), size);
    Ok(image.pixels.as_chunks::<4>().0.to_vec())
}

fn decode_row(
    format: TextureFormat,
    color0_transparent: bool,
    texels: &[u8],
) -> Result<Vec<[u8; 4]>, Fault> {
    let source = Source {
        texels,
        words: &[],
        indices: &[],
    };
    decode(format, (4, 1), color0_transparent, &source)
}

const fn with_alpha([r, g, b]: Rgb, alpha: u8) -> [u8; 4] {
    [r, g, b, alpha]
}

#[test]
fn indexed_texels_pick_their_palette_color() -> Result<(), Fault> {
    let rows: [(TextureFormat, &[u8]); 3] = [
        (TextureFormat::Color4, &[0b11_10_01_00]),
        (TextureFormat::Color16, &[0x10, 0x32]),
        (TextureFormat::Color256, &[0, 1, 2, 3]),
    ];
    for (format, texels) in rows {
        for (color0_transparent, first_alpha) in [(false, 255), (true, 0)] {
            assert_eq!(
                decode_row(format, color0_transparent, texels)?,
                [
                    with_alpha(RED, first_alpha),
                    with_alpha(GREEN, 255),
                    with_alpha(BLUE, 255),
                    with_alpha(DUSK, 255),
                ],
                "{format:?}"
            );
        }
    }
    Ok(())
}

#[test]
fn translucent_texels_carry_their_own_alpha() -> Result<(), Fault> {
    for color0_transparent in [false, true] {
        let three_bits = [7 << 5, 4 << 5 | 1, 1 << 5 | 2, 2 << 5 | 3];
        assert_eq!(
            decode_row(TextureFormat::A3I5, color0_transparent, &three_bits)?,
            [
                with_alpha(RED, 255),
                with_alpha(GREEN, 148),
                with_alpha(BLUE, 33),
                with_alpha(DUSK, 74),
            ]
        );
        let five_bits = [31 << 3, 16 << 3 | 1, 8 << 3 | 2, 3];
        assert_eq!(
            decode_row(TextureFormat::A5I3, color0_transparent, &five_bits)?,
            [
                with_alpha(RED, 255),
                with_alpha(GREEN, 132),
                with_alpha(BLUE, 66),
                with_alpha(DUSK, 0),
            ]
        );
    }
    Ok(())
}

#[test]
fn direct_texels_hold_their_color_and_opacity() -> Result<(), Fault> {
    let texels = halves(&[0x801F, 0x03E0, 0xFC00, 0x1208]);
    assert_eq!(
        decode_row(TextureFormat::Direct16, false, &texels)?,
        [
            with_alpha(RED, 255),
            with_alpha(GREEN, 0),
            with_alpha(BLUE, 255),
            with_alpha(DUSK, 0),
        ]
    );
    Ok(())
}

#[test]
fn compressed_blocks_place_and_mix_their_colors() -> Result<(), Fault> {
    const PICKS: [[usize; 4]; 4] = [[0, 1, 2, 3], [0, 0, 0, 0], [1, 1, 1, 1], [2, 2, 2, 2]];
    const CLEAR: [u8; 4] = [0; 4];
    let opaque = |color| with_alpha(color, 255);
    let blocks = [
        [opaque(RED), opaque(GREEN), opaque(BLUE), CLEAR],
        [opaque(RED), opaque(GREEN), opaque([123, 123, 0]), CLEAR],
        [opaque(DUSK), opaque(BLUE), opaque(GREEN), opaque(RED)],
        [
            opaque(RED),
            opaque(GREEN),
            opaque([156, 90, 0]),
            opaque([90, 156, 0]),
        ],
    ];
    let source = Source {
        texels: &[],
        words: &[0b11_10_01_00, 0x00, 0x55, 0xAA].repeat(4),
        indices: &halves(&[0, 1 << 14, 2 << 14 | 2, 3 << 14]),
    };
    let pixels = decode(TextureFormat::Compressed4x4, (8, 8), false, &source)?;
    for (at, pixel) in pixels.iter().enumerate() {
        let (x, y) = (at % 8, at / 8);
        let block = blocks[y / 4 * 2 + x / 4];
        assert_eq!(*pixel, block[PICKS[y % 4][x % 4]], "({x}, {y})");
    }
    Ok(())
}
