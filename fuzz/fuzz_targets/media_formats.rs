#![no_main]

use libfuzzer_sys::fuzz_target;
use playdqmj1_core::formats::audio::Sdat;
use playdqmj1_core::formats::audio::sbnk::Sbnk;
use playdqmj1_core::formats::audio::sseq::Sseq;
use playdqmj1_core::formats::audio::swar::Swar;
use playdqmj1_core::formats::g2d::ncgr::{Ncgr, RawTiles};
use playdqmj1_core::formats::g2d::nclr::{ColorDepth, Nclr, RawPalette};
use playdqmj1_core::formats::g2d::nscr::{Nscr, RawScreen};
use playdqmj1_core::formats::g3d::nsbca::Nsbca;
use playdqmj1_core::formats::g3d::nsbma::Nsbma;
use playdqmj1_core::formats::g3d::nsbmd::Nsbmd;
use playdqmj1_core::formats::g3d::nsbta::Nsbta;
use playdqmj1_core::formats::g3d::nsbtx::Nsbtx;

fuzz_target!(|data: &[u8]| {
    let _ = Nsbmd::parse(data);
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
    let _ = Sdat::parse(data);
    let _ = Sseq::parse(data);
    let _ = Sbnk::parse(data);
    let _ = Swar::parse(data);
});
