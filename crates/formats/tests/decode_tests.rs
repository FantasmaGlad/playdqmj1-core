use playdqmj1_formats::FormatError;
use playdqmj1_formats::audio::sbnk::{Instrument, InstrumentRecord, NotePatch};
use playdqmj1_formats::audio::{SDAT_HEADER_LEN, Sdat};
use playdqmj1_formats::g3d::gx::{GxCommand, GxStream, Primitive, param_words};

fn gx_bytes(opcodes: [u8; 4], params: &[u32]) -> Vec<u8> {
    let mut out = opcodes.to_vec();
    for p in params {
        out.extend_from_slice(&p.to_le_bytes());
    }
    out
}

#[test]
fn gx_param_counts_follow_the_geometry_engine_table() {
    let expected = [
        (0x16, 16),
        (0x17, 12),
        (0x18, 16),
        (0x19, 12),
        (0x1A, 9),
        (0x1B, 3),
        (0x23, 2),
        (0x34, 32),
        (0x41, 0),
        (0x72, 1),
    ];
    for (opcode, words) in expected {
        assert_eq!(param_words(opcode), Some(words), "opcode {opcode:#x}");
    }
    assert_eq!(param_words(0x35), None);
}

#[test]
fn gx_stream_decodes_packed_vertex_commands() -> Result<(), FormatError> {
    let bytes = gx_bytes(
        [0x40, 0x20, 0x23, 0x24],
        &[
            2,
            0x7C1F,
            0xF000_1000,
            0x0000_0800,
            (0x3FF << 20) | (0x200 << 10) | 1,
        ],
    );
    let mut more = gx_bytes([0x28, 0x22, 0x41, 0x00], &[0x3FF, 0xFFF0_0010]);
    let mut all = bytes;
    all.append(&mut more);
    let commands: Vec<GxCommand<'_>> = GxStream::new(&all).collect::<Result<_, _>>()?;
    assert_eq!(
        commands,
        [
            GxCommand::Begin(Primitive::TriangleStrip),
            GxCommand::Color { r: 31, g: 0, b: 31 },
            GxCommand::Vertex {
                x: 0x1000,
                y: -0x1000,
                z: 0x0800
            },
            GxCommand::Vertex {
                x: 64,
                y: -32_768,
                z: -64
            },
            GxCommand::VertexDiff { x: -1, y: 0, z: 0 },
            GxCommand::TexCoord { s: 16, t: -16 },
            GxCommand::End,
        ]
    );
    Ok(())
}

#[test]
fn gx_stream_stops_on_unknown_opcode_and_truncated_parameters() {
    let unknown = gx_bytes([0x20, 0x35, 0x41, 0x41], &[0]);
    let results: Vec<_> = GxStream::new(&unknown).collect();
    assert_eq!(results.len(), 2);
    assert!(matches!(
        results[1],
        Err(FormatError::UnknownRecord {
            table: "GX",
            kind: 0x35
        })
    ));

    let truncated = gx_bytes([0x23, 0x41, 0x00, 0x00], &[0]);
    let results: Vec<_> = GxStream::new(&truncated).collect();
    assert!(matches!(results[..], [Err(FormatError::Truncated { .. })]));

    let partial_word: Vec<_> = GxStream::new(&[0x41, 0x00]).collect();
    assert_eq!(
        partial_word,
        [Err(FormatError::Truncated {
            expected: 4,
            actual: 2,
        })]
    );
    let mut trailing = gx_bytes([0x41, 0x00, 0x00, 0x00], &[]);
    trailing.push(0x41);
    let results: Vec<_> = GxStream::new(&trailing).collect();
    assert_eq!(
        results,
        [
            Ok(GxCommand::End),
            Err(FormatError::Truncated {
                expected: 8,
                actual: 5,
            }),
        ]
    );
    assert_eq!(GxStream::new(&[]).count(), 0);
}

fn patch_bytes(kind: u8, wave: u16, base_key: u8) -> [u8; 12] {
    let mut out = [0u8; 12];
    out[0] = kind;
    out[2..4].copy_from_slice(&wave.to_le_bytes());
    out[4..6].copy_from_slice(&1u16.to_le_bytes());
    out[6] = base_key;
    out[7..12].copy_from_slice(&[127, 100, 90, 80, 64]);
    out
}

#[test]
fn sbnk_records_decode_single_drum_set_and_key_split() -> Result<(), FormatError> {
    let single_data = &patch_bytes(1, 7, 60)[2..];
    let single = InstrumentRecord {
        record_type: 1,
        offset: 0,
        data: single_data,
    }
    .instrument()?;
    let expected = NotePatch {
        kind: 1,
        wave: 7,
        wave_archive: 1,
        base_key: 60,
        attack: 127,
        decay: 100,
        sustain: 90,
        release: 80,
        pan: 64,
    };
    assert_eq!(single, Instrument::Single(expected));

    let mut drum = vec![36, 37];
    drum.extend_from_slice(&patch_bytes(1, 3, 36));
    drum.extend_from_slice(&patch_bytes(2, 4, 37));
    let drum = InstrumentRecord {
        record_type: 16,
        offset: 0,
        data: &drum,
    }
    .instrument()?;
    assert_eq!(drum.resolve(37).map(|p| (p.kind, p.wave)), Some((2, 4)));
    assert_eq!(drum.resolve(35), None);
    assert_eq!(drum.resolve(38), None);

    let mut split = vec![48, 72, 0, 0, 0, 0, 0, 0];
    split.extend_from_slice(&patch_bytes(1, 10, 40));
    split.extend_from_slice(&patch_bytes(1, 11, 60));
    let split = InstrumentRecord {
        record_type: 17,
        offset: 0,
        data: &split,
    }
    .instrument()?;
    assert_eq!(split.resolve(48).map(|p| p.wave), Some(10));
    assert_eq!(split.resolve(49).map(|p| p.wave), Some(11));
    assert_eq!(split.resolve(73), None);
    Ok(())
}

#[test]
fn sbnk_records_reject_unknown_kinds_and_short_tables() {
    let unknown = InstrumentRecord {
        record_type: 9,
        offset: 0,
        data: &[0; 10],
    };
    assert!(matches!(
        unknown.instrument(),
        Err(FormatError::UnknownRecord {
            table: "SBNK",
            kind: 9
        })
    ));
    let short_drum = InstrumentRecord {
        record_type: 16,
        offset: 0,
        data: &[36, 40, 1, 0],
    };
    assert!(matches!(
        short_drum.instrument(),
        Err(FormatError::Truncated { .. })
    ));
    let reversed = InstrumentRecord {
        record_type: 16,
        offset: 0,
        data: &[40, 36],
    };
    assert!(matches!(
        reversed.instrument(),
        Err(FormatError::InvalidBlock { .. })
    ));
}

#[test]
fn sbc_stream_decodes_flagged_parameters_and_stops_at_end() -> Result<(), FormatError> {
    use playdqmj1_formats::g3d::sbc::{BlendTerm, RenderCommand, RenderStream};
    let bytes = [
        0x06, 1, 0, 0, 0x66, 2, 1, 0, 5, 6, 0x24, 3, 0x05, 4, 0x09, 7, 2, 0, 1, 128, 1, 2, 128,
        0x2B, 0x01, 0x05, 9,
    ];
    let commands: Vec<RenderCommand<'_>> = RenderStream::new(&bytes).collect::<Result<_, _>>()?;
    assert_eq!(commands.len(), 7);
    assert_eq!(
        commands[0],
        RenderCommand::Node {
            node: 1,
            parent: 0,
            flags: 0,
            store: None,
            load: None
        }
    );
    assert_eq!(
        commands[1],
        RenderCommand::Node {
            node: 2,
            parent: 1,
            flags: 0,
            store: Some(5),
            load: Some(6)
        }
    );
    assert_eq!(commands[2], RenderCommand::Material { material: 3 });
    assert_eq!(commands[3], RenderCommand::Shape { polygon: 4 });
    let terms: Vec<BlendTerm> = commands[4].blend_terms().collect();
    assert_eq!(
        terms,
        [
            BlendTerm {
                stack: 0,
                node: 1,
                weight: 128
            },
            BlendTerm {
                stack: 1,
                node: 2,
                weight: 128
            }
        ]
    );
    assert_eq!(commands[5], RenderCommand::PosScale { inverse: true });
    assert_eq!(commands[6], RenderCommand::End);
    Ok(())
}

#[test]
fn sbc_stream_rejects_unknown_and_truncated_commands_without_panicking() {
    use playdqmj1_formats::g3d::sbc::RenderStream;
    assert!(matches!(
        RenderStream::new(&[0x0A]).next(),
        Some(Err(FormatError::UnknownRecord {
            table: "SBC",
            kind: 0x0A
        }))
    ));
    assert!(matches!(
        RenderStream::new(&[0x66, 1, 0, 0, 5]).next(),
        Some(Err(FormatError::Truncated { .. }))
    ));
    assert!(matches!(
        RenderStream::new(&[0x09, 0, 3, 0, 0]).next(),
        Some(Err(FormatError::Truncated { .. }))
    ));
    assert!(matches!(RenderStream::new(&[0x07, 1]).next(), Some(Ok(_))));
}

#[test]
fn sbc_stream_reports_a_missing_end() {
    use playdqmj1_formats::g3d::sbc::{RenderCommand, RenderStream};
    let truncated = |len: usize| FormatError::Truncated {
        expected: len + 1,
        actual: len,
    };
    let results: Vec<_> = RenderStream::new(&[0x04, 3]).collect();
    assert_eq!(
        results,
        [
            Ok(RenderCommand::Material { material: 3 }),
            Err(truncated(2)),
        ]
    );
    let empty: Vec<_> = RenderStream::new(&[]).collect();
    assert_eq!(empty, [Err(truncated(0))]);
    let ended: Vec<_> = RenderStream::new(&[0x01, 0x00]).collect();
    assert_eq!(ended, [Ok(RenderCommand::End)]);
}

#[test]
fn ima_adpcm_follows_the_step_table_and_rejects_bad_headers() -> Result<(), FormatError> {
    use playdqmj1_formats::audio::wave::decode_ima_adpcm;
    assert_eq!(decode_ima_adpcm(&[0, 0, 0, 0, 0x07])?, [11, 13]);
    assert_eq!(
        decode_ima_adpcm(&[0xFE, 0x7F, 88, 0, 0x77])?,
        [32_767, 32_767]
    );
    assert!(matches!(
        decode_ima_adpcm(&[0, 0, 89, 0]),
        Err(FormatError::InvalidBlock { .. })
    ));
    assert!(matches!(
        decode_ima_adpcm(&[0, 0]),
        Err(FormatError::Truncated { .. })
    ));
    Ok(())
}

#[test]
fn sdat_lists_are_measured_before_their_entries_are_read() {
    let mut archive = symbol_archive(&[], &[]);
    let info_at = archive.windows(4).position(|w| w == b"INFO").unwrap_or(0);
    archive[info_at + 8..info_at + 12].copy_from_slice(&60u32.to_le_bytes());
    archive[info_at + 60..info_at + 64].copy_from_slice(&8_192u32.to_le_bytes());
    assert_eq!(
        Sdat::parse(&archive),
        Err(FormatError::Truncated {
            expected: 64 + 8_192 * 4,
            actual: 64,
        })
    );
}

fn symbol_archive(name_offsets: &[u32], names: &[u8]) -> Vec<u8> {
    let len = |bytes: usize| u32::try_from(bytes).unwrap_or(u32::MAX).to_le_bytes();
    let mut symb = b"SYMB".to_vec();
    symb.extend_from_slice(&[0; 4]);
    symb.extend_from_slice(&len(12));
    symb.extend_from_slice(&len(name_offsets.len()));
    let names_start = 16 + name_offsets.len() * 4;
    for &offset in name_offsets {
        symb.extend_from_slice(&len(names_start + offset as usize));
    }
    symb.extend_from_slice(names);

    let mut info = b"INFO".to_vec();
    info.resize(64, 0);
    let mut fat = b"FAT ".to_vec();
    fat.resize(12, 0);

    let mut out = b"SDAT".to_vec();
    out.extend_from_slice(&0xFEFFu16.to_le_bytes());
    out.resize(16, 0);
    let mut start = SDAT_HEADER_LEN;
    for block in [&symb, &info, &fat] {
        out.extend_from_slice(&len(start));
        out.extend_from_slice(&len(block.len()));
        start += block.len();
    }
    out.resize(SDAT_HEADER_LEN, 0);
    for block in [&symb, &info, &fat] {
        out.extend_from_slice(block);
    }
    out
}

#[test]
fn sdat_symbols_never_outgrow_their_block() -> Result<(), FormatError> {
    let distinct = Sdat::parse(&symbol_archive(&[0, 4], b"ONE\0TWO\0"))?.into_index();
    assert_eq!(
        distinct.sequence_symbols(),
        [Some("ONE".to_owned()), Some("TWO".to_owned())]
    );

    let mut name = vec![b'A'; 60_000];
    name.push(0);
    assert!(matches!(
        Sdat::parse(&symbol_archive(&vec![0; 8_192], &name)),
        Err(FormatError::TooManyRecords {
            table: "SDAT_SYMB_names",
            count: 120_000,
            max: 92_785,
        })
    ));
    Ok(())
}
