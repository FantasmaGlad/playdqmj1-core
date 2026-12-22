use super::container::{
    Damage, Seeds, container, dictionary, dictionary_len, len_u16, len_u32, put,
};
use playdqmj1_core::formats::g3d::nsbtx::{BTX0_MAGIC, Nsbtx, TEX0_MAGIC, Tex0};
use playdqmj1_core::formats::g3d::texture::decode_texture;

const TEX0_HEADER_LEN: usize = 0x3C;
const PALETTE_LEN: usize = 512;
const BITS_PER_TEXEL: [usize; 8] = [0, 8, 2, 4, 8, 2, 8, 16];
const COMPRESSED: u8 = 5;

struct Texture {
    names: [Vec<u8>; 2],
    format: u8,
    width: usize,
    height: usize,
    texels: Vec<u8>,
    block_indices: Vec<u8>,
    palette: Vec<u8>,
    param: u32,
}

impl Texture {
    fn build(seeds: &mut Seeds<'_>) -> Self {
        let format = 1 + seeds.byte() % 7;
        let shape = seeds.byte();
        let (s_shift, t_shift) = (u32::from(shape & 1), u32::from(shape >> 1 & 1));
        let (width, height) = (8 << s_shift, 8 << t_shift);
        let texel_len = width * height * BITS_PER_TEXEL[usize::from(format)] / 8;
        let pattern = seeds.take(32);
        let repeat = |len: usize| pattern.iter().copied().cycle().take(len).collect();
        let block_indices = if format == COMPRESSED {
            let indices = (0..width * height / 16).map(|_| [seeds.byte() & 0x1F, seeds.byte()]);
            indices.flat_map(|[low, mode]| [low, mode & 0xC0]).collect()
        } else {
            Vec::new()
        };
        Self {
            names: [seeds.name(), seeds.name()],
            format,
            width,
            height,
            texels: repeat(texel_len),
            block_indices,
            palette: repeat(PALETTE_LEN),
            param: s_shift << 20
                | t_shift << 23
                | u32::from(format) << 26
                | u32::from(shape >> 2 & 1) << 29,
        }
    }

    fn encode(&self) -> Vec<u8> {
        let texture_dict = TEX0_HEADER_LEN;
        let palette_dict = texture_dict + dictionary_len(1, 8);
        let texels = palette_dict + dictionary_len(1, 4);
        let indices = texels + self.texels.len();
        let palette = indices + self.block_indices.len();
        let mut block = vec![0; TEX0_HEADER_LEN];
        put(&mut block, 0, &TEX0_MAGIC);
        put(&mut block, 4, &len_u32(palette + PALETTE_LEN));
        let (size_at, offset_at) = match self.format {
            COMPRESSED => (0x1C, 0x24),
            _ => (0x0C, 0x14),
        };
        put(&mut block, size_at, &len_u16(self.texels.len() / 8));
        put(&mut block, offset_at, &len_u32(texels));
        put(&mut block, 0x28, &len_u32(indices));
        put(&mut block, 0x0E, &len_u16(texture_dict));
        put(&mut block, 0x30, &len_u16(PALETTE_LEN / 8));
        put(&mut block, 0x34, &len_u16(palette_dict));
        put(&mut block, 0x38, &len_u32(palette));
        let record = [self.param.to_le_bytes(), [0; 4]].concat();
        block.extend(dictionary(&self.names[..1], &[record]));
        block.extend(dictionary(&self.names[1..], &[vec![0; 4]]));
        block.extend([&self.texels[..], &self.block_indices, &self.palette].concat());
        block
    }

    fn check(&self, tex0: &Tex0<'_>) {
        let ([texture], [palette]) = (tex0.textures(), tex0.palettes()) else {
            panic!("one texture and one palette were written");
        };
        assert_eq!(texture.name.as_bytes(), self.names[0]);
        assert_eq!(palette.name.as_bytes(), self.names[1]);
        assert_eq!(tex0.palette_data(), self.palette);
        let image = decode_texture(tex0, texture, Some(palette)).unwrap_or_else(|err| {
            panic!("a complete texture was refused: {err}");
        });
        assert_eq!(
            (usize::from(image.width), usize::from(image.height)),
            (self.width, self.height)
        );
        assert_eq!(image.pixels.len(), self.width * self.height * 4);
    }
}

pub fn build_tex0(seeds: &mut Seeds<'_>) -> Vec<u8> {
    Texture::build(seeds).encode()
}

pub fn exercise(tex0: &Tex0<'_>) {
    let palette = tex0.palettes().first();
    for texture in tex0.textures() {
        let _ = decode_texture(tex0, texture, palette);
        let _ = decode_texture(tex0, texture, None);
        let found = tex0.texture(&texture.name.to_string());
        assert_eq!(found.map(|t| t.name), Some(texture.name));
    }
    for palette in tex0.palettes() {
        let found = tex0.palette(&palette.name.to_string());
        assert_eq!(found.map(|p| p.name), Some(palette.name));
    }
}

pub fn fuzz(damage: Damage<'_>, mut seeds: Seeds<'_>) {
    let built = Texture::build(&mut seeds);
    let bytes = container(&BTX0_MAGIC, &[built.encode()]);
    match Nsbtx::parse(&bytes) {
        Ok(parsed) => built.check(&parsed.tex0),
        Err(err) => panic!("a complete texture file was refused: {err}"),
    }
    if let Ok(parsed) = Nsbtx::parse(&damage.apply(bytes)) {
        exercise(&parsed.tex0);
    }
}
