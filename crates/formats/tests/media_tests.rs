use playdqmj1_formats::FormatError;
use playdqmj1_formats::audio::sbnk::Sbnk;
use playdqmj1_formats::audio::sseq::Sseq;
use playdqmj1_formats::audio::swar::Swar;
use playdqmj1_formats::audio::wave::decode_wave;
use playdqmj1_formats::audio::{SDAT_HEADER_LEN, Sdat, SdatIndex};
use playdqmj1_formats::g2d::bgr555_to_rgba;
use playdqmj1_formats::g2d::ncgr::{Ncgr, RawTiles};
use playdqmj1_formats::g2d::nclr::{ColorDepth, Nclr, RawPalette};
use playdqmj1_formats::g2d::nscr::{Nscr, RawScreen};
use playdqmj1_formats::g3d::NitroDict;
use playdqmj1_formats::g3d::model::{MaterialSet, ModelInfo};
use playdqmj1_formats::g3d::nsbca::Nsbca;
use playdqmj1_formats::g3d::nsbma::Nsbma;
use playdqmj1_formats::g3d::nsbmd::Nsbmd;
use playdqmj1_formats::g3d::nsbta::Nsbta;
use playdqmj1_formats::g3d::nsbtx::{Nsbtx, Tex0};
use playdqmj1_formats::g3d::sbc::RenderCommand;
use playdqmj1_formats::g3d::texture::decode_texture;
use playdqmj1_nds::{FpkArchive, Rom};

#[test]
fn parses_synthetic_nitro_2d_formats() -> Result<(), FormatError> {
    assert_eq!(bgr555_to_rgba(0x001F, true), [255, 0, 0, 255]);
    assert_eq!(bgr555_to_rgba(0x03E0, true), [0, 255, 0, 255]);
    assert_eq!(bgr555_to_rgba(0x7C00, true), [0, 0, 255, 255]);
    assert_eq!(bgr555_to_rgba(0x7FFF, false), [255, 255, 255, 0]);

    let mut pal_buf = Vec::new();
    pal_buf.extend_from_slice(b"RLCN");
    pal_buf.extend_from_slice(&0xFEFFu16.to_le_bytes());
    pal_buf.extend_from_slice(&0x0100u16.to_le_bytes());
    pal_buf.extend_from_slice(&44u32.to_le_bytes());
    pal_buf.extend_from_slice(&16u16.to_le_bytes());
    pal_buf.extend_from_slice(&1u16.to_le_bytes());
    pal_buf.extend_from_slice(b"TTLP");
    pal_buf.extend_from_slice(&28u32.to_le_bytes());
    pal_buf.extend_from_slice(&3u32.to_le_bytes());
    pal_buf.extend_from_slice(&0u32.to_le_bytes());
    pal_buf.extend_from_slice(&4u32.to_le_bytes());
    pal_buf.extend_from_slice(&16u32.to_le_bytes());
    pal_buf.extend_from_slice(&0x0000u16.to_le_bytes());
    pal_buf.extend_from_slice(&0x001Fu16.to_le_bytes());
    let pal = Nclr::parse(&pal_buf)?;
    assert_eq!(pal.depth, ColorDepth::Bpp4);
    assert_eq!(pal.color_count(), 2);
    assert_eq!(pal.color_rgba(1), Some([255, 0, 0, 255]));

    let mut tiles_buf = Vec::new();
    tiles_buf.extend_from_slice(b"RGCN");
    tiles_buf.extend_from_slice(&0xFEFFu16.to_le_bytes());
    tiles_buf.extend_from_slice(&0x0101u16.to_le_bytes());
    tiles_buf.extend_from_slice(&80u32.to_le_bytes());
    tiles_buf.extend_from_slice(&16u16.to_le_bytes());
    tiles_buf.extend_from_slice(&1u16.to_le_bytes());
    tiles_buf.extend_from_slice(b"RAHC");
    tiles_buf.extend_from_slice(&64u32.to_le_bytes());
    tiles_buf.extend_from_slice(&1u16.to_le_bytes());
    tiles_buf.extend_from_slice(&1u16.to_le_bytes());
    tiles_buf.extend_from_slice(&3u32.to_le_bytes());
    tiles_buf.extend_from_slice(&0u32.to_le_bytes());
    tiles_buf.extend_from_slice(&0u32.to_le_bytes());
    tiles_buf.extend_from_slice(&32u32.to_le_bytes());
    tiles_buf.extend_from_slice(&24u32.to_le_bytes());
    tiles_buf.extend_from_slice(&[0x12u8; 32]);
    let chr = Ncgr::parse(&tiles_buf)?;
    assert_eq!(chr.tiles_x, 1);
    assert_eq!(chr.tiles_y, 1);
    assert_eq!(chr.tile_bytes().len(), 32);

    let mut screen_buf = Vec::new();
    screen_buf.extend_from_slice(b"RCSN");
    screen_buf.extend_from_slice(&0xFEFFu16.to_le_bytes());
    screen_buf.extend_from_slice(&0x0100u16.to_le_bytes());
    screen_buf.extend_from_slice(&40u32.to_le_bytes());
    screen_buf.extend_from_slice(&16u16.to_le_bytes());
    screen_buf.extend_from_slice(&1u16.to_le_bytes());
    screen_buf.extend_from_slice(b"NRCS");
    screen_buf.extend_from_slice(&24u32.to_le_bytes());
    screen_buf.extend_from_slice(&8u16.to_le_bytes());
    screen_buf.extend_from_slice(&8u16.to_le_bytes());
    screen_buf.extend_from_slice(&0u32.to_le_bytes());
    screen_buf.extend_from_slice(&4u32.to_le_bytes());
    screen_buf.extend_from_slice(&0x2C05u16.to_le_bytes());
    screen_buf.extend_from_slice(&0x0001u16.to_le_bytes());
    let scr = Nscr::parse(&screen_buf)?;
    assert_eq!(scr.entry_count(), 2);
    let e0 = scr.get(0);
    assert!(e0.is_some());
    if let Some(entry) = e0 {
        assert_eq!(entry.tile_index, 5);
        assert!(entry.flip_x);
        assert!(entry.flip_y);
        assert_eq!(entry.palette_index, 2);
    }
    Ok(())
}

#[test]
fn rejects_corrupt_media_inputs_without_panicking() {
    assert!(Nsbmd::parse(b"BAD!").is_err());
    assert!(Nsbtx::parse(b"BAD!").is_err());
    assert!(Nsbca::parse(b"BAD!").is_err());
    assert!(Nsbta::parse(b"BAD!").is_err());
    assert!(Nsbma::parse(b"BAD!").is_err());
    assert!(Ncgr::parse(b"BAD!").is_err());
    assert!(Nclr::parse(b"BAD!").is_err());
    assert!(Nscr::parse(b"BAD!").is_err());
    assert!(Sdat::parse(b"BAD!").is_err());
    assert!(Sseq::parse(b"BAD!").is_err());
    assert!(Sbnk::parse(b"BAD!").is_err());
    assert!(Swar::parse(b"BAD!").is_err());
}

fn build_minimal_nsbmd_with_block_size(model_block_size: u32) -> Vec<u8> {
    let mut mdl = Vec::new();
    mdl.extend_from_slice(b"MDL0");
    mdl.extend_from_slice(&0u32.to_le_bytes());

    mdl.push(0);
    mdl.push(1);
    mdl.extend_from_slice(&40u16.to_le_bytes());
    mdl.extend_from_slice(&8u16.to_le_bytes());
    mdl.extend_from_slice(&16u16.to_le_bytes());
    mdl.extend_from_slice(&[0u8; 8]);
    mdl.extend_from_slice(&4u16.to_le_bytes());
    mdl.extend_from_slice(&24u16.to_le_bytes());
    let model_offset = 48u32;
    mdl.extend_from_slice(&model_offset.to_le_bytes());
    let mut name = [0u8; 16];
    name[..4].copy_from_slice(b"hero");
    mdl.extend_from_slice(&name);

    let mut model = [0u8; 40];
    model[0..4].copy_from_slice(&model_block_size.to_le_bytes());
    mdl.extend_from_slice(&model);
    let mdl_len = u32::try_from(mdl.len()).unwrap_or(0);
    mdl[4..8].copy_from_slice(&mdl_len.to_le_bytes());

    let mut buf = Vec::new();
    buf.extend_from_slice(b"BMD0");
    buf.extend_from_slice(&0xFEFFu16.to_le_bytes());
    buf.extend_from_slice(&2u16.to_le_bytes());
    let total_len = u32::try_from(20 + mdl.len()).unwrap_or(0);
    buf.extend_from_slice(&total_len.to_le_bytes());
    buf.extend_from_slice(&16u16.to_le_bytes());
    buf.extend_from_slice(&1u16.to_le_bytes());
    buf.extend_from_slice(&20u32.to_le_bytes());
    buf.extend_from_slice(&mdl);
    buf
}

#[test]
fn rejects_small_nsbmd_block_size_and_high_dict_offset() {
    let malformed = build_minimal_nsbmd_with_block_size(16);
    assert!(matches!(
        Nsbmd::parse(&malformed),
        Err(FormatError::InvalidBlock {
            format: "MDL0",
            size: 16,
            ..
        })
    ));

    assert!(matches!(
        NitroDict::parse(&[0u8; 8], usize::MAX - 2, "MDL0"),
        Err(FormatError::Truncated { .. })
    ));
    assert!(matches!(
        NitroDict::parse(&[0u8; 4], usize::MAX, "MDL0"),
        Err(FormatError::Truncated { .. })
    ));
}

fn decode_bound_textures(
    set: &MaterialSet<'_>,
    tex0: &Tex0<'_>,
    decoded: &mut usize,
) -> Result<(), FormatError> {
    for binding in &set.textures {
        let Some(texture) = tex0.texture(binding.name) else {
            continue;
        };
        for &material in binding.materials {
            let palette = set
                .palettes
                .iter()
                .find(|p| p.materials.contains(&material))
                .and_then(|p| tex0.palette(p.name));
            let image = decode_texture(tex0, texture, palette)?;
            assert_eq!(
                image.pixels.len(),
                usize::from(image.width) * usize::from(image.height) * 4
            );
            *decoded += 1;
        }
    }
    Ok(())
}

fn check_model_structure(info: &ModelInfo<'_>) -> Result<(), FormatError> {
    let set = info.materials()?;
    assert_eq!(set.materials.len(), usize::from(info.material_count));
    let nodes = info.nodes()?;
    assert_eq!(nodes.len(), usize::from(info.node_count));
    for node in &nodes {
        let r = node.rotation.map(|v| f64::from(v) / 4096.0);
        let det = r[0] * (r[4] * r[8] - r[5] * r[7]) - r[1] * (r[3] * r[8] - r[5] * r[6])
            + r[2] * (r[3] * r[7] - r[4] * r[6]);
        assert!((det.abs() - 1.0).abs() < 0.001, "{}: det {det}", node.name);
    }
    let binds = info.inverse_binds()?;
    assert!(binds.is_empty() || binds.len() == nodes.len());
    let mut ended = false;
    for command in info.render_commands()? {
        match command? {
            RenderCommand::Material { material } => {
                assert!(usize::from(material) < set.materials.len());
            }
            RenderCommand::Shape { polygon } => {
                assert!(polygon < info.polygon_count);
            }
            RenderCommand::Node { node, parent, .. } => {
                assert!(node < info.node_count && parent < info.node_count);
            }
            RenderCommand::End => ended = true,
            _ => {}
        }
    }
    assert!(ended);
    Ok(())
}

fn check_g3d_blob(blob: &[u8], counts: &mut [usize; 6]) -> Result<(), FormatError> {
    if blob.starts_with(b"BMD0") {
        let model = Nsbmd::parse(blob)?;
        assert_ne!(model.models(), []);
        for info in model.models() {
            check_model_structure(info)?;
            if let Some(tex0) = model.textures() {
                decode_bound_textures(&info.materials()?, tex0, &mut counts[5])?;
            }
            let polygons = info.polygons()?;
            assert_eq!(polygons.len(), usize::from(info.polygon_count));
            assert!(info.pos_scale()? > 0);
            for polygon in &polygons {
                for command in polygon.commands() {
                    command?;
                }
            }
        }
        counts[0] += 1;
    } else if blob.starts_with(b"BTX0") {
        let tex = Nsbtx::parse(blob)?;
        assert!(!tex.tex0.textures().is_empty() || !tex.tex0.palettes().is_empty());
        counts[1] += 1;
    } else if blob.starts_with(b"BCA0") {
        let anim = Nsbca::parse(blob)?;
        assert_ne!(anim.animations(), []);
        counts[2] += 1;
    } else if blob.starts_with(b"BTA0") {
        let anim = Nsbta::parse(blob)?;
        assert_ne!(anim.animations(), []);
        counts[3] += 1;
    } else if blob.starts_with(b"BMA0") {
        let anim = Nsbma::parse(blob)?;
        assert_ne!(anim.animations(), []);
        counts[4] += 1;
    }
    Ok(())
}

#[test]
fn parses_all_real_eur_3d_2d_and_audio_assets_when_present()
-> Result<(), Box<dyn std::error::Error>> {
    let rom_path = std::path::Path::new("../../../roms/eur/dqmj1-eur.nds");
    if !rom_path.is_file() {
        return Ok(());
    }
    let bytes = std::fs::read(rom_path)?;
    let rom = Rom::parse(&bytes)?;
    let fs = rom.nitrofs();

    let mut g3d_counts = [0usize; 6];
    let mut pal_count = 0usize;
    let mut chr_count = 0usize;
    let mut scr_count = 0usize;

    for entry in fs.entries() {
        let payload = fs.file_by_id(usize::from(entry.file_id))?;
        if payload.starts_with(b"FPK\0") {
            let fpk = FpkArchive::parse(payload)?;
            for inner in fpk.entries() {
                check_g3d_blob(inner.data, &mut g3d_counts)?;
            }
        } else {
            check_g3d_blob(payload, &mut g3d_counts)?;
        }
        let ext = std::path::Path::new(&entry.path)
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("");
        if ext.eq_ignore_ascii_case("pal") {
            assert!(RawPalette::parse(payload)?.color_count() > 0);
            pal_count += 1;
        } else if ext.eq_ignore_ascii_case("chr") {
            assert!(RawTiles::parse(payload, ColorDepth::Bpp4)?.tile_count() > 0);
            chr_count += 1;
        } else if ext.eq_ignore_ascii_case("scr") {
            assert!(RawScreen::parse(payload)?.entry_count() > 0);
            scr_count += 1;
        }
    }

    assert_eq!(g3d_counts[..5], [1_069, 441, 1_477, 474, 271]);
    assert!(g3d_counts[5] > 4_000, "{}", g3d_counts[5]);
    assert_eq!((pal_count, chr_count, scr_count), (286, 60, 60));

    let Some(sdat_res) = fs.file_by_path("sound_data.sdat") else {
        return Err("missing sound_data.sdat".into());
    };
    let sdat_res = sdat_res.map_err(|err| err.to_string());
    let sdat = Sdat::parse(sdat_res.clone()?)?;
    assert_eq!(sdat.fat().len(), 394);
    assert_eq!(sdat.sequences().len(), 181);
    assert_eq!(sdat.banks().len(), 31);
    assert_eq!(sdat.wave_archives().len(), 31);
    assert_eq!(sdat.streams().len(), 208);
    let symbols = sdat.sequence_symbols();
    assert_eq!(symbols.len(), sdat.sequences().len());
    assert_eq!(symbols.iter().filter(|name| name.is_none()).count(), 1);
    assert_eq!(symbols.get(1).and_then(Option::as_deref), Some("STOP_BGM"));
    let sdat_bytes = sdat_res?;
    let head_len = SdatIndex::head_len(&sdat_bytes[..SDAT_HEADER_LEN])?;
    assert_eq!(head_len, 0x5D6C);
    let index = SdatIndex::parse(&sdat_bytes[..head_len], sdat_bytes.len())?;
    assert_eq!(&index, sdat.index());

    let mut parsed_seqs = 0usize;
    for seq in sdat.sequences().iter().flatten() {
        let raw = sdat.file_data(seq.file_id)?;
        let parsed = Sseq::parse(raw)?;
        assert_ne!(parsed.bytecode(), []);
        parsed_seqs += 1;
    }
    assert!(parsed_seqs > 100);

    let mut parsed_banks = 0usize;
    for bank in sdat.banks().iter().flatten() {
        let raw = sdat.file_data(bank.file_id)?;
        let parsed = Sbnk::parse(raw)?;
        assert_ne!(parsed.instruments(), []);
        for record in parsed.instruments().iter().flatten() {
            record.instrument()?;
        }
        parsed_banks += 1;
    }
    assert_eq!(parsed_banks, 31);

    let mut parsed_waves = 0usize;
    let mut total_samples = 0usize;
    for wa in sdat.wave_archives().iter().flatten() {
        let raw = sdat.file_data(wa.file_id)?;
        let parsed = Swar::parse(raw)?;
        total_samples += parsed.waves().len();
        for swav in parsed.waves() {
            let pcm = decode_wave(swav)?;
            assert_ne!(pcm.samples, []);
        }
        parsed_waves += 1;
    }
    assert_eq!(parsed_waves, 31);
    assert_eq!(total_samples, 404);
    Ok(())
}
