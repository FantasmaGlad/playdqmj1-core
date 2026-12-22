use playdqmj1_core::formats::audio::wave::decode_ima_adpcm;
use playdqmj1_core::formats::g2d::ncgr::RawTiles;
use playdqmj1_core::formats::g2d::nclr::{ColorDepth, RawPalette};
use playdqmj1_core::formats::g2d::nscr::RawScreen;
use playdqmj1_core::formats::g3d::gx::GxStream;
use playdqmj1_core::formats::g3d::sbc::RenderStream;

pub fn fuzz(data: &[u8]) {
    fuzz_2d(data);
    GxStream::new(data).for_each(drop);
    for command in RenderStream::new(data).flatten() {
        command.blend_terms().for_each(drop);
    }
    if let Ok(samples) = decode_ima_adpcm(data) {
        assert_eq!(samples.len(), (data.len() - 4) * 2);
    }
}

fn fuzz_2d(data: &[u8]) {
    let index = data.first().copied().map_or(0, usize::from);
    if let Ok(palette) = RawPalette::parse(data) {
        for index in [index, palette.color_count(), usize::MAX] {
            let found = palette.color_rgba(index).is_some();
            assert_eq!(found, index < palette.color_count());
        }
    }
    if let Ok(screen) = RawScreen::parse(data) {
        for index in [index, screen.entry_count(), usize::MAX] {
            assert_eq!(screen.get(index).is_some(), index < screen.entry_count());
        }
    }
    for depth in [ColorDepth::Bpp4, ColorDepth::Bpp8] {
        if let Ok(tiles) = RawTiles::parse(data, depth) {
            assert!(tiles.tile_count() > 0);
        }
    }
}
