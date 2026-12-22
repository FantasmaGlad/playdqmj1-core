mod rom;

use playdqmj1_formats::FormatError;
use playdqmj1_formats::audio::sbnk::Sbnk;
use playdqmj1_formats::audio::sseq::Sseq;
use playdqmj1_formats::audio::swar::Swar;
use playdqmj1_formats::audio::wave::decode_wave;
use playdqmj1_formats::audio::{SDAT_HEADER_LEN, Sdat, SdatIndex};
use playdqmj1_formats::g2d::bgr555_to_rgba;
use playdqmj1_formats::g2d::ncgr::RawTiles;
use playdqmj1_formats::g2d::nclr::{ColorDepth, RawPalette};
use playdqmj1_formats::g2d::nscr::{RawScreen, ScreenEntry};
use playdqmj1_formats::g3d::NitroDict;
use playdqmj1_formats::g3d::model::{MaterialSet, ModelInfo};
use playdqmj1_formats::g3d::name::ResourceName;
use playdqmj1_formats::g3d::nsbca::Nsbca;
use playdqmj1_formats::g3d::nsbma::Nsbma;
use playdqmj1_formats::g3d::nsbmd::Nsbmd;
use playdqmj1_formats::g3d::nsbta::Nsbta;
use playdqmj1_formats::g3d::nsbtx::{Nsbtx, PaletteInfo, Tex0, TextureFormat, TextureInfo};
use playdqmj1_formats::g3d::sbc::RenderCommand;
use playdqmj1_formats::g3d::texture::decode_texture;
use playdqmj1_nds::{FpkArchive, Rom};

#[test]
fn parses_synthetic_raw_2d_formats() -> Result<(), FormatError> {
    assert_eq!(bgr555_to_rgba(0x001F, true), [255, 0, 0, 255]);
    assert_eq!(bgr555_to_rgba(0x03E0, true), [0, 255, 0, 255]);
    assert_eq!(bgr555_to_rgba(0x7C00, true), [0, 0, 255, 255]);
    assert_eq!(bgr555_to_rgba(0x7FFF, false), [255, 255, 255, 0]);

    let pal = RawPalette::parse(&[0x00, 0x00, 0x1F, 0x00])?;
    assert_eq!(pal.color_count(), 2);
    assert_eq!(pal.color_rgba(0), Some([0, 0, 0, 0]));
    assert_eq!(pal.color_rgba(1), Some([255, 0, 0, 255]));
    assert_eq!(pal.color_rgba(2), None);

    let tiles = RawTiles::parse(&[0x12; 64], ColorDepth::Bpp4)?;
    assert_eq!(tiles.tile_count(), 2);
    assert_eq!(
        RawTiles::parse(tiles.as_bytes(), ColorDepth::Bpp8)?.tile_count(),
        1
    );

    let screen = RawScreen::parse(&[0x05, 0x2C, 0x01, 0x00])?;
    assert_eq!(screen.entry_count(), 2);
    assert_eq!(
        screen.get(0),
        Some(ScreenEntry {
            tile_index: 5,
            flip_x: true,
            flip_y: true,
            palette_index: 2,
        })
    );
    Ok(())
}

#[test]
fn rejects_corrupt_media_inputs_without_panicking() {
    assert!(Nsbmd::parse(b"BAD!").is_err());
    assert!(Nsbtx::parse(b"BAD!").is_err());
    assert!(Nsbca::parse(b"BAD!").is_err());
    assert!(Nsbta::parse(b"BAD!").is_err());
    assert!(Nsbma::parse(b"BAD!").is_err());
    assert!(RawPalette::parse(b"BAD").is_err());
    assert!(RawTiles::parse(b"BAD!", ColorDepth::Bpp4).is_err());
    assert!(RawScreen::parse(b"BAD").is_err());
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
        NitroDict::parse(&[0u8; 8], usize::MAX - 2),
        Err(FormatError::Truncated { .. })
    ));
    assert!(matches!(
        NitroDict::parse(&[0u8; 4], usize::MAX),
        Err(FormatError::Truncated { .. })
    ));
}

#[test]
fn reports_the_block_missing_from_a_nitro_container() {
    let mut buf = build_minimal_nsbmd_with_block_size(40);
    assert!(Nsbmd::parse(&buf).is_ok());
    buf[20..24].copy_from_slice(b"TEX0");
    assert_eq!(
        Nsbmd::parse(&buf),
        Err(FormatError::MissingBlock {
            format: "NSBMD",
            magic: *b"MDL0",
        })
    );
    assert_eq!(
        Nsbtx::parse(&buf),
        Err(FormatError::InvalidMagic {
            expected: *b"BTX0",
            actual: *b"BMD0",
        })
    );
    buf[4] = 0;
    assert_eq!(Nsbmd::parse(&buf), Err(FormatError::InvalidBom(0xFE00)));
    assert_eq!(
        Nsbmd::parse(&buf[..15]),
        Err(FormatError::Truncated {
            expected: 16,
            actual: 15,
        })
    );
}

#[test]
fn resource_names_keep_bytes_that_are_not_text() -> Result<(), FormatError> {
    let mut buf = build_minimal_nsbmd_with_block_size(40);
    let name_at = buf.windows(4).position(|w| w == b"hero").unwrap_or(0);
    buf[name_at + 2..name_at + 4].copy_from_slice(&[0x82, 0x8A]);
    let parsed = Nsbmd::parse(&buf)?;
    let names: Vec<_> = parsed.models().iter().map(|model| model.name).collect();
    assert_eq!(names, [ResourceName::from_padded(b"he\x82\x8A\0\0")]);
    assert_eq!(names[0].as_bytes(), b"he\x82\x8A");
    assert_eq!(names[0].to_string(), "he{82}{8a}");
    assert!(names[0].matches_text("he{82}{8a}"));
    assert!(!names[0].matches_text("he"));
    assert!(!names[0].matches_text(""));
    Ok(())
}

#[test]
fn resource_name_text_is_unique_and_debug_output_is_escaped() {
    let byte = ResourceName::from_padded(b"\x82");
    let literal = ResourceName::from_padded(b"{82}");
    assert_eq!(byte.to_string(), "{82}");
    assert_eq!(literal.to_string(), "{7b}82}");
    assert!(byte.matches_text("{82}") && !literal.matches_text("{82}"));
    assert!(literal.matches_text("{7b}82}") && !byte.matches_text("{7b}82}"));

    let text = "a\u{1b}[31m\n\"b'\u{e9}";
    let name = ResourceName::from_padded(text.as_bytes());
    assert_eq!(format!("{name:?}"), format!("{text:?}"));
    assert_eq!(
        format!("{:?}", ResourceName::from_padded(b"\x1b\"\x82")),
        r#""\x1b\"\x82""#
    );
}

fn tex0_with_palette_bytes(palette: [u8; 8]) -> Vec<u8> {
    let mut block = vec![0; 0x44];
    block[..4].copy_from_slice(b"TEX0");
    block[0x0E] = 0x3C;
    block[0x30] = 1;
    block[0x34] = 0x3C;
    block[0x38] = 0x44;
    block.extend_from_slice(&palette);
    block
}

#[test]
fn oversized_textures_fail_on_their_source_before_the_image_exists() -> Result<(), FormatError> {
    let block = tex0_with_palette_bytes([0x1F; 8]);
    let tex0 = Tex0::parse_block(&block)?;
    assert_eq!(tex0.palette_data(), [0x1F; 8]);
    let decode = |format, palette_offset: Option<u32>| {
        let texture = TextureInfo {
            name: ResourceName::from_padded(b"big"),
            vram_offset: 0,
            width: 1_024,
            height: 1_024,
            format,
            color0_transparent: false,
            flags: 0,
        };
        let palette = palette_offset.map(|offset| PaletteInfo {
            name: ResourceName::from_padded(b"big"),
            offset,
            color4_flag: false,
        });
        decode_texture(&tex0, &texture, palette.as_ref()).err()
    };
    let truncated = |expected| {
        Some(FormatError::Truncated {
            expected,
            actual: 0,
        })
    };
    let no_palette = |offset| {
        Some(FormatError::InvalidBlock {
            format: "TEX0_palette",
            offset,
            size: 8,
        })
    };
    assert!(matches!(
        decode(TextureFormat::None, Some(0)),
        Some(FormatError::UnknownRecord { .. })
    ));
    assert_eq!(decode(TextureFormat::Direct16, None), truncated(1 << 21));
    for (format, texel_bytes) in [
        (TextureFormat::Color4, 1 << 18),
        (TextureFormat::Color16, 1 << 19),
        (TextureFormat::Color256, 1 << 20),
        (TextureFormat::A3I5, 1 << 20),
        (TextureFormat::A5I3, 1 << 20),
        (TextureFormat::Compressed4x4, 1 << 18),
    ] {
        assert_eq!(decode(format, Some(0)), truncated(texel_bytes));
        assert_eq!(decode(format, None), no_palette(0));
        assert_eq!(decode(format, Some(8)), no_palette(8));
    }
    Ok(())
}

fn decode_bound_textures(
    set: &MaterialSet<'_>,
    tex0: &Tex0<'_>,
    decoded: &mut usize,
) -> Result<(), FormatError> {
    for binding in &set.textures {
        assert_ne!(binding.name.as_bytes(), []);
        let Some(texture) = tex0.texture(&binding.name.to_string()) else {
            continue;
        };
        for &material in binding.materials {
            let palette = set
                .palettes
                .iter()
                .find(|p| p.materials.contains(&material))
                .and_then(|p| tex0.palette(&p.name.to_string()));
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
#[ignore = "requires a EUR ROM in PLAYDQMJ1_ROM_EUR"]
fn parses_all_real_eur_3d_2d_and_audio_assets() -> Result<(), Box<dyn std::error::Error>> {
    let bytes = rom::read_eur()?;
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
