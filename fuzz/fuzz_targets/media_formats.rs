#![no_main]

use libfuzzer_sys::fuzz_target;
use playdqmj1_core::formats::audio::sbnk::Sbnk;
use playdqmj1_core::formats::audio::sseq::Sseq;
use playdqmj1_core::formats::audio::swar::Swar;
use playdqmj1_core::formats::audio::wave::{decode_ima_adpcm, decode_wave};
use playdqmj1_core::formats::audio::{Sdat, SdatIndex};
use playdqmj1_core::formats::g2d::ncgr::RawTiles;
use playdqmj1_core::formats::g2d::nclr::{ColorDepth, RawPalette};
use playdqmj1_core::formats::g2d::nscr::RawScreen;
use playdqmj1_core::formats::g3d::gx::GxStream;
use playdqmj1_core::formats::g3d::nsbca::Nsbca;
use playdqmj1_core::formats::g3d::nsbma::Nsbma;
use playdqmj1_core::formats::g3d::nsbmd::Nsbmd;
use playdqmj1_core::formats::g3d::nsbta::Nsbta;
use playdqmj1_core::formats::g3d::nsbtx::Nsbtx;
use playdqmj1_core::formats::g3d::sbc::RenderStream;
use playdqmj1_core::formats::g3d::texture::decode_texture;

fn fuzz_raw_2d(data: &[u8]) {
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

fuzz_target!(|data: &[u8]| {
    if let Ok(model) = Nsbmd::parse(data) {
        for info in model.models() {
            let _ = info.pos_scale();
            let _ = info.materials();
            let _ = info.nodes();
            let _ = info.inverse_binds();
            if let Ok(stream) = info.render_commands() {
                for command in stream.flatten() {
                    command.blend_terms().for_each(drop);
                }
            }
            for polygon in info.polygons().into_iter().flatten() {
                polygon.commands().for_each(drop);
            }
        }
    }
    GxStream::new(data).for_each(drop);
    if let Ok(btx) = Nsbtx::parse(data) {
        let palette = btx.tex0.palettes().first();
        for texture in btx.tex0.textures() {
            let _ = decode_texture(&btx.tex0, texture, palette);
        }
    }
    let _ = Nsbca::parse(data);
    let _ = Nsbta::parse(data);
    let _ = Nsbma::parse(data);
    fuzz_raw_2d(data);
    if let Ok(sdat) = Sdat::parse(data) {
        let symbols = sdat.sequence_symbols().iter().flatten();
        assert!(symbols.map(String::len).sum::<usize>() <= data.len());
        for file_id in 0..=u16::try_from(sdat.fat().len()).unwrap_or(u16::MAX) {
            let _ = sdat.file_data(file_id);
        }
    }
    if let Ok(head_len) = SdatIndex::head_len(data) {
        let _ = SdatIndex::parse(&data[..head_len.min(data.len())], data.len());
    }
    RenderStream::new(data).for_each(drop);
    let _ = Sseq::parse(data);
    if let Ok(bank) = Sbnk::parse(data) {
        for record in bank.instruments().iter().flatten() {
            if let Ok(instrument) = record.instrument() {
                let _ = instrument.resolve(data.first().copied().unwrap_or(60));
            }
        }
    }
    if let Ok(swar) = Swar::parse(data) {
        for swav in swar.waves() {
            let _ = decode_wave(swav);
        }
    }
    let _ = decode_ima_adpcm(data);
});
