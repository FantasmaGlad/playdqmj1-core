#![no_main]

use libfuzzer_sys::fuzz_target;
use playdqmj1_core::formats::audio::Sdat;
use playdqmj1_core::formats::audio::sbnk::Sbnk;
use playdqmj1_core::formats::audio::sseq::Sseq;
use playdqmj1_core::formats::audio::swar::Swar;
use playdqmj1_core::formats::g2d::ncgr::{Ncgr, RawTiles};
use playdqmj1_core::formats::g2d::nclr::{ColorDepth, Nclr, RawPalette};
use playdqmj1_core::formats::g2d::nscr::{Nscr, RawScreen};
use playdqmj1_core::formats::g3d::gx::GxStream;
use playdqmj1_core::formats::g3d::nsbca::Nsbca;
use playdqmj1_core::formats::g3d::nsbma::Nsbma;
use playdqmj1_core::formats::g3d::nsbmd::Nsbmd;
use playdqmj1_core::formats::g3d::nsbta::Nsbta;
use playdqmj1_core::formats::g3d::nsbtx::Nsbtx;

fuzz_target!(|data: &[u8]| {
    if let Ok(model) = Nsbmd::parse(data) {
        for info in model.models() {
            let _ = info.pos_scale();
            for polygon in info.polygons().into_iter().flatten() {
                polygon.commands().for_each(drop);
            }
        }
    }
    GxStream::new(data).for_each(drop);
    let _ = Nsbtx::parse(data);
    let _ = Nsbca::parse(data);
    let _ = Nsbta::parse(data);
    let _ = Nsbma::parse(data);
    let _ = Nclr::parse(data);
    let _ = Ncgr::parse(data);
    let _ = Nscr::parse(data);
    let _ = RawPalette::parse(data);
    let _ = RawTiles::parse(data, ColorDepth::Bpp4);
    let _ = RawScreen::parse(data);
    if let Ok(sdat) = Sdat::parse(data) {
        let _ = sdat.sequence_symbols();
    }
    let _ = Sseq::parse(data);
    if let Ok(bank) = Sbnk::parse(data) {
        for record in bank.instruments().iter().flatten() {
            if let Ok(instrument) = record.instrument() {
                let _ = instrument.resolve(data.first().copied().unwrap_or(60));
            }
        }
    }
    let _ = Swar::parse(data);
});
