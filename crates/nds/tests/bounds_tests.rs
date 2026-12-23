mod synthetic;

use playdqmj1_nds::nitrofs::MAX_DIR_DEPTH;
use playdqmj1_nds::{NdsError, NitroIndex, Rom, nds_crc16};

use synthetic::{build_synthetic_rom, shared_subtable_fnt, unit_fat};

fn patch_header(rom: &mut [u8], offset: usize, value: u32) {
    rom[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
    let crc = nds_crc16(&rom[..0x15E]);
    rom[0x15E..0x160].copy_from_slice(&crc.to_le_bytes());
}

#[test]
fn processor_binaries_stay_inside_the_rom() {
    for (section, offset, size_field) in [("arm9", 0x0400, 0x02C), ("arm7", 0x0500, 0x03C)] {
        let mut rom = build_synthetic_rom(*b"AJRP");
        let available = 0x3000 - offset;
        patch_header(&mut rom, size_field, available);
        assert!(Rom::parse(&rom).is_ok(), "{section}");
        for size in [available + 1, u32::MAX] {
            patch_header(&mut rom, size_field, size);
            assert_eq!(
                Rom::parse(&rom).err(),
                Some(NdsError::InvalidRange {
                    section,
                    offset: offset as usize,
                    size: size as usize,
                })
            );
        }
    }
}

#[test]
fn overlays_name_a_file_of_the_allocation_table() {
    let mut rom = build_synthetic_rom(*b"AJRP");
    rom[0x0818] = 2;
    assert!(Rom::parse(&rom).is_ok());
    rom[0x0818] = 3;
    assert_eq!(
        Rom::parse(&rom).err(),
        Some(NdsError::InvalidFileId {
            file_id: 3,
            fat_count: 3,
        })
    );
}

#[test]
fn a_file_never_ends_before_it_starts() {
    let fnt = shared_subtable_fnt(1, "", &["f"]);
    let parse = |start: u8, end: u8| {
        let fat = [0, 0, 0, 0, 1, 0, 0, 0, start, 0, 0, 0, end, 0, 0, 0];
        NitroIndex::from_tables(&fnt, &fat, 4)
    };
    assert!(parse(2, 2).is_ok());
    assert_eq!(
        parse(2, 1).err(),
        Some(NdsError::EntryOutOfBounds {
            index: 1,
            offset: 2,
            size: 0,
        })
    );
}

#[test]
fn file_and_directory_names_hold_no_separator() -> Result<(), NdsError> {
    let parse = |directory: &str, file: &str| {
        let fnt = shared_subtable_fnt(2, directory, &[file]);
        NitroIndex::from_tables(&fnt, &unit_fat(1), 1)
    };
    assert_eq!(parse("d", "a.b")?.entries()[0].path, "d/a.b");
    for bad in ["a/b", "/", "a\\b", "a\0b"] {
        assert_eq!(parse("d", bad).err(), Some(NdsError::InvalidFileName));
        assert_eq!(parse(bad, "f").err(), Some(NdsError::InvalidFileName));
    }
    assert_eq!(parse("", "f").err(), Some(NdsError::InvalidFileName));
    Ok(())
}

fn nested_directories(depth: u16) -> Vec<u8> {
    let main_len = (u32::from(depth) + 1) * 8;
    let mut fnt = Vec::new();
    for dir in 0..=depth {
        fnt.extend((main_len + u32::from(dir) * 5).to_le_bytes());
        fnt.extend(0u16.to_le_bytes());
        let parent = 0xF000 + dir.saturating_sub(1);
        fnt.extend(if dir == 0 { depth + 1 } else { parent }.to_le_bytes());
    }
    for child in 1..=depth {
        fnt.extend([0x81, b'd']);
        fnt.extend((0xF000 + child).to_le_bytes());
        fnt.push(0);
    }
    fnt.extend(b"\x01f\0");
    fnt
}

#[test]
fn directories_nest_up_to_the_depth_limit() -> Result<(), Box<dyn std::error::Error>> {
    let parse = |depth| NitroIndex::from_tables(&nested_directories(depth), &unit_fat(1), 1);
    let limit = u16::try_from(MAX_DIR_DEPTH)?;
    let deepest = parse(limit)?;
    let path = format!("{}f", "d/".repeat(MAX_DIR_DEPTH));
    assert!(deepest.entry_by_path(&path).is_some());
    let refused = NdsError::DirectoryDepthExceeded(MAX_DIR_DEPTH);
    assert_eq!(parse(limit + 1).err(), Some(refused));
    Ok(())
}
