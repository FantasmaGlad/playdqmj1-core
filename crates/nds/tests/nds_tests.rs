use playdqmj1_nds::digest::{RomHasher, sha256};
use playdqmj1_nds::nitrofs::{MAX_DIR_DEPTH, MAX_FAT_ENTRIES};
use playdqmj1_nds::region::REGION_PROFILES;
use playdqmj1_nds::{
    Arm9Table, Banner, FpkArchive, HEADER_READ_LEN, Header, Language, NdsError, NitroFs,
    NitroIndex, Region, RegionProfile, Rom, RomIndex, RomLayout, RomTables, SubPack, TableRange,
    nds_crc16,
};

fn read_eur() -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let path = std::env::var("PLAYDQMJ1_ROM_EUR")
        .map_err(|err| format!("PLAYDQMJ1_ROM_EUR must name a EUR ROM: {err}"))?;
    std::fs::read(&path).map_err(|err| format!("{path}: {err}").into())
}

fn build_synthetic_rom(game_code: [u8; 4]) -> Vec<u8> {
    let mut rom = vec![0u8; 0x3000];
    rom[0x000..0x009].copy_from_slice(b"DQM:JOKER");
    rom[0x00C..0x010].copy_from_slice(&game_code);
    rom[0x010..0x012].copy_from_slice(b"GD");
    rom[0x014] = 0x0A;

    rom[0x020..0x024].copy_from_slice(&0x0400u32.to_le_bytes());
    rom[0x024..0x028].copy_from_slice(&0x0200_0800u32.to_le_bytes());
    rom[0x028..0x02C].copy_from_slice(&0x0200_0000u32.to_le_bytes());
    rom[0x02C..0x030].copy_from_slice(&0x0100u32.to_le_bytes());

    rom[0x030..0x034].copy_from_slice(&0x0500u32.to_le_bytes());
    rom[0x034..0x038].copy_from_slice(&0x0238_0000u32.to_le_bytes());
    rom[0x038..0x03C].copy_from_slice(&0x0238_0000u32.to_le_bytes());
    rom[0x03C..0x040].copy_from_slice(&0x0100u32.to_le_bytes());

    rom[0x040..0x044].copy_from_slice(&0x0600u32.to_le_bytes());
    rom[0x044..0x048].copy_from_slice(&0x0080u32.to_le_bytes());

    rom[0x048..0x04C].copy_from_slice(&0x0700u32.to_le_bytes());
    rom[0x04C..0x050].copy_from_slice(&0x0018u32.to_le_bytes());

    rom[0x050..0x054].copy_from_slice(&0x0800u32.to_le_bytes());
    rom[0x054..0x058].copy_from_slice(&0x0020u32.to_le_bytes());

    rom[0x068..0x06C].copy_from_slice(&0x1000u32.to_le_bytes());
    rom[0x080..0x084].copy_from_slice(&0x3000u32.to_le_bytes());
    rom[0x084..0x088].copy_from_slice(&0x0200u32.to_le_bytes());

    let logo_crc = nds_crc16(&rom[0x0C0..0x15C]);
    rom[0x15C..0x15E].copy_from_slice(&logo_crc.to_le_bytes());
    let header_crc = nds_crc16(&rom[0x000..0x15E]);
    rom[0x15E..0x160].copy_from_slice(&header_crc.to_le_bytes());

    rom[0x0600..0x0604].copy_from_slice(&16u32.to_le_bytes());
    rom[0x0604..0x0606].copy_from_slice(&1u16.to_le_bytes());
    rom[0x0606..0x0608].copy_from_slice(&2u16.to_le_bytes());
    rom[0x0608..0x060C].copy_from_slice(&32u32.to_le_bytes());
    rom[0x060C..0x060E].copy_from_slice(&2u16.to_le_bytes());
    rom[0x060E..0x0610].copy_from_slice(&0xF000u16.to_le_bytes());

    let root_sub = &mut rom[0x0610..0x0620];
    root_sub[0] = 5;
    root_sub[1..6].copy_from_slice(b"a.bin");
    root_sub[6] = 0x80 | 3;
    root_sub[7..10].copy_from_slice(b"dwc");
    root_sub[10..12].copy_from_slice(&0xF001u16.to_le_bytes());
    root_sub[12] = 0;

    let dwc_sub = &mut rom[0x0620..0x0630];
    dwc_sub[0] = 5;
    dwc_sub[1..6].copy_from_slice(b"u.bin");
    dwc_sub[6] = 0;

    rom[0x0700..0x0704].copy_from_slice(&0x0900u32.to_le_bytes());
    rom[0x0704..0x0708].copy_from_slice(&0x0910u32.to_le_bytes());
    rom[0x0708..0x070C].copy_from_slice(&0x0920u32.to_le_bytes());
    rom[0x070C..0x0710].copy_from_slice(&0x0928u32.to_le_bytes());
    rom[0x0710..0x0714].copy_from_slice(&0x0930u32.to_le_bytes());
    rom[0x0714..0x0718].copy_from_slice(&0x0934u32.to_le_bytes());

    rom[0x0920..0x0928].copy_from_slice(b"PAYLOAD1");
    rom[0x0930..0x0934].copy_from_slice(b"DWC!");

    rom[0x0800..0x0804].copy_from_slice(&0u32.to_le_bytes());
    rom[0x0804..0x0808].copy_from_slice(&0x0218_4B40u32.to_le_bytes());
    rom[0x0808..0x080C].copy_from_slice(&0x10u32.to_le_bytes());
    rom[0x0818..0x081C].copy_from_slice(&0u32.to_le_bytes());

    rom[0x1000..0x1002].copy_from_slice(&1u16.to_le_bytes());
    let title_utf16: Vec<u8> = "DQMJ1".encode_utf16().flat_map(u16::to_le_bytes).collect();
    rom[0x1240..0x1240 + title_utf16.len()].copy_from_slice(&title_utf16);
    let banner_crc = nds_crc16(&rom[0x1020..0x1840]);
    rom[0x1002..0x1004].copy_from_slice(&banner_crc.to_le_bytes());

    rom
}

#[test]
fn parses_valid_synthetic_rom() -> Result<(), NdsError> {
    let bytes = build_synthetic_rom(*b"AJRP");
    let rom = Rom::parse(&bytes)?;
    assert_eq!(rom.header().title_str(), "DQM:JOKER");
    assert_eq!(rom.header().game_code_str(), "AJRP");
    assert_eq!(rom.profile().region, Region::Eur);
    assert_eq!(rom.profile().languages.len(), 5);
    assert_eq!(rom.arm9()?.len(), 0x100);
    assert_eq!(rom.arm7()?.len(), 0x100);
    assert_eq!(rom.arm9_overlays().len(), 1);
    assert_eq!(rom.overlay_bytes(&rom.arm9_overlays()[0])?.len(), 0x10);
    assert_eq!(rom.nitrofs().entries().len(), 2);
    assert_eq!(
        rom.nitrofs().file_by_path("a.bin").transpose()?,
        Some(b"PAYLOAD1".as_slice())
    );
    assert_eq!(
        rom.nitrofs().file_by_path("dwc/u.bin").transpose()?,
        Some(b"DWC!".as_slice())
    );
    let banner = rom.banner()?;
    assert!(matches!(banner, Some(Banner { version: 1, .. })));
    if let Some(b) = banner {
        assert_eq!(b.titles[0], "DQMJ1");
    }
    Ok(())
}

#[test]
fn arm9_tables_are_located_by_their_ram_address() -> Result<(), NdsError> {
    let mut bytes = build_synthetic_rom(*b"AJRP");
    bytes[0x04F0..0x0500].copy_from_slice(b"sixteen bytes ok");
    let rom = Rom::parse(&bytes)?;
    let table = |ram_address, len| Arm9Table { ram_address, len };
    assert_eq!(
        rom.header().arm9_table(table(0x0200_00F0, 0x10))?,
        TableRange {
            offset: 0x04F0,
            size: 0x10,
        }
    );
    assert_eq!(
        rom.arm9_table(table(0x0200_00F0, 0x10))?,
        b"sixteen bytes ok"
    );
    for (ram_address, len) in [
        (0x0200_00F0, 0x11),
        (0x0200_0100, 1),
        (0x01FF_FFFF, 1),
        (u32::MAX, 1),
        (0x0200_0001, u32::MAX),
    ] {
        assert_eq!(
            rom.arm9_table(table(ram_address, len)),
            Err(NdsError::InvalidRange {
                section: "arm9 table",
                offset: ram_address as usize,
                size: len as usize,
            })
        );
    }
    Ok(())
}

#[test]
fn every_region_has_a_distinct_code() {
    let codes = REGION_PROFILES.iter().map(|profile| {
        let code = profile.region.code();
        (&profile.game_code[..], code)
    });
    assert!(codes.eq([
        (&b"AJRP"[..], "EUR"),
        (&b"AJRE"[..], "USA"),
        (&b"AJRJ"[..], "JPN"),
    ]));
}

#[test]
fn only_the_european_game_has_a_known_bonus_table() {
    let known = REGION_PROFILES.iter().map(|profile| {
        let table = profile.skill_bonuses;
        (
            profile.region,
            table.map(|table| (table.ram_address, table.len)),
        )
    });
    assert!(known.eq([
        (Region::Eur, Some((0x0207_5CC0, 24))),
        (Region::Usa, None),
        (Region::Jpn, None),
    ]));
}

#[test]
fn rejects_corrupt_header_and_unknown_region() {
    assert!(matches!(
        Header::parse(&[0u8; 10]),
        Err(NdsError::Truncated { .. })
    ));

    let mut bad_crc = build_synthetic_rom(*b"AJRP");
    bad_crc[0x000] ^= 0xFF;
    assert!(matches!(
        Header::parse(&bad_crc),
        Err(NdsError::InvalidHeaderCrc { .. })
    ));

    let mut bad_logo = build_synthetic_rom(*b"AJRP");
    bad_logo[0x0C0] ^= 0xFF;
    let hdr_crc = nds_crc16(&bad_logo[0x000..0x15E]);
    bad_logo[0x15E..0x160].copy_from_slice(&hdr_crc.to_le_bytes());
    assert!(matches!(
        Header::parse(&bad_logo),
        Err(NdsError::InvalidLogoCrc { .. })
    ));

    let unknown = build_synthetic_rom(*b"XXXX");
    assert!(matches!(
        Rom::parse(&unknown),
        Err(NdsError::UnsupportedRegion(_))
    ));
}

#[test]
fn detects_fnt_directory_cycle() {
    let mut rom = build_synthetic_rom(*b"AJRP");
    rom[0x0620] = 0x80 | 4;
    rom[0x0621..0x0625].copy_from_slice(b"loop");
    rom[0x0625..0x0627].copy_from_slice(&0xF000u16.to_le_bytes());
    rom[0x0627] = 0;

    let res = NitroFs::parse(
        &rom,
        TableRange {
            offset: 0x0600,
            size: 0x0080,
        },
        TableRange {
            offset: 0x0700,
            size: 0x0018,
        },
    );
    assert!(matches!(res, Err(NdsError::DirectoryCycle(0xF000))));
}

fn shared_subtable_fnt(dir_count: u16, dir_name: &str, file_names: &[&str]) -> Vec<u8> {
    let byte = |len: usize| u8::try_from(len).unwrap_or(0);
    let main_len = usize::from(dir_count) * 8;
    let mut root_sub = Vec::new();
    for idx in 1..dir_count {
        root_sub.push(0x80 | byte(dir_name.len()));
        root_sub.extend_from_slice(dir_name.as_bytes());
        root_sub.extend_from_slice(&(0xF000u16 + idx).to_le_bytes());
    }
    root_sub.push(0);

    let offset = |at: usize| u32::try_from(at).unwrap_or(0).to_le_bytes();
    let mut fnt = Vec::new();
    fnt.extend_from_slice(&offset(main_len));
    fnt.extend_from_slice(&0u16.to_le_bytes());
    fnt.extend_from_slice(&dir_count.to_le_bytes());
    for _ in 1..dir_count {
        fnt.extend_from_slice(&offset(main_len + root_sub.len()));
        fnt.extend_from_slice(&0u16.to_le_bytes());
        fnt.extend_from_slice(&0xF000u16.to_le_bytes());
    }
    fnt.extend_from_slice(&root_sub);
    for name in file_names {
        fnt.push(byte(name.len()));
        fnt.extend_from_slice(name.as_bytes());
    }
    fnt.push(0);
    fnt
}

fn unit_fat(count: usize) -> Vec<u8> {
    [0, 0, 0, 0, 1, 0, 0, 0].repeat(count)
}

#[test]
fn rejects_fnt_entry_explosion_across_shared_subtables() {
    let names = vec!["f"; 9_000];
    let fnt = shared_subtable_fnt(9, "d", &names);
    let res = NitroIndex::from_tables(&fnt, &unit_fat(names.len()), 1);
    assert!(matches!(
        res,
        Err(NdsError::TooManyEntries {
            section: "fnt_files",
            max: MAX_FAT_ENTRIES,
            ..
        })
    ));
}

#[test]
fn rejects_fnt_path_explosion_across_shared_subtables() {
    let dir_name = "d".repeat(127);
    let file_name = "f".repeat(127);
    let names = vec![file_name.as_str(); 60];
    let fnt = shared_subtable_fnt(60, &dir_name, &names);
    let max = fnt.len() * MAX_DIR_DEPTH;
    let res = NitroIndex::from_tables(&fnt, &unit_fat(names.len()), 1);
    assert_eq!(
        res.err(),
        Some(NdsError::TooManyEntries {
            section: "fnt_path_bytes",
            count: max - max % 255 + 255,
            max,
        })
    );
}

#[test]
fn path_lookup_returns_the_last_entry_of_a_repeated_path() -> Result<(), NdsError> {
    let fnt = shared_subtable_fnt(3, "d", &["b", "a", "b"]);
    let index = NitroIndex::from_tables(&fnt, &unit_fat(3), 1)?;
    assert_eq!(index.entries().len(), 6);
    let position = |path: &str| {
        let found = index.entry_by_path(path)?;
        index.entries().iter().position(|e| core::ptr::eq(e, found))
    };
    assert_eq!(position("d/a"), Some(4));
    assert_eq!(position("d/b"), Some(5));
    assert_eq!(position("d/c"), None);
    assert_eq!(position(""), None);
    Ok(())
}

#[test]
fn handles_max_file_id_and_u32_max_subtable_offset() -> Result<(), NdsError> {
    let mut rom = vec![0u8; MAX_FAT_ENTRIES * 8 + 32];
    let fat_off = 32usize;
    for idx in 0..MAX_FAT_ENTRIES {
        let base = fat_off + idx * 8;
        rom[base..base + 4].copy_from_slice(&0u32.to_le_bytes());
        rom[base + 4..base + 8].copy_from_slice(&1u32.to_le_bytes());
    }
    rom[0..4].copy_from_slice(&8u32.to_le_bytes());
    rom[4..6].copy_from_slice(&u16::MAX.to_le_bytes());
    rom[6..8].copy_from_slice(&1u16.to_le_bytes());
    rom[8] = 1;
    rom[9] = b'a';
    rom[10] = 0;

    let fat_range = TableRange {
        offset: u32::try_from(fat_off).unwrap_or(0),
        size: u32::try_from(MAX_FAT_ENTRIES * 8).unwrap_or(0),
    };
    let fs = NitroFs::parse(
        &rom,
        TableRange {
            offset: 0,
            size: 16,
        },
        fat_range,
    )?;
    assert_eq!(fs.entries().len(), 1);
    assert_eq!(fs.entries()[0].file_id, u16::MAX);

    rom[10] = 1;
    rom[11] = b'b';
    rom[12] = 0;
    let overflow = NitroFs::parse(
        &rom,
        TableRange {
            offset: 0,
            size: 16,
        },
        fat_range,
    );
    assert!(matches!(
        overflow,
        Err(NdsError::TooManyEntries {
            section: "fnt_files",
            max: MAX_FAT_ENTRIES,
            ..
        })
    ));

    rom[0..4].copy_from_slice(&u32::MAX.to_le_bytes());
    let truncated = NitroFs::parse(
        &rom,
        TableRange {
            offset: 0,
            size: 16,
        },
        fat_range,
    );
    assert!(matches!(truncated, Err(NdsError::Truncated { .. })));
    Ok(())
}

#[test]
fn parses_and_validates_fpk_and_subpack() -> Result<(), NdsError> {
    let mut fpk = Vec::new();
    fpk.extend_from_slice(b"FPK\0");
    fpk.extend_from_slice(&1u32.to_le_bytes());
    let mut name = [0u8; 32];
    name[..9].copy_from_slice(b"test.bmd0");
    fpk.extend_from_slice(&name);
    fpk.extend_from_slice(&48u32.to_le_bytes());
    fpk.extend_from_slice(&4u32.to_le_bytes());
    fpk.extend_from_slice(b"BMD0");

    let archive = FpkArchive::parse(&fpk)?;
    assert_eq!(archive.entries().len(), 1);
    assert_eq!(
        archive.get("test.bmd0").map(|e| e.data),
        Some(b"BMD0".as_slice())
    );

    let mut bad_fpk = fpk.clone();
    bad_fpk[0] = b'X';
    assert!(matches!(
        FpkArchive::parse(&bad_fpk),
        Err(NdsError::InvalidMagic { .. })
    ));

    let mut pack = Vec::new();
    pack.extend_from_slice(&2u32.to_le_bytes());
    pack.extend_from_slice(&0u32.to_le_bytes());
    pack.extend_from_slice(&3u32.to_le_bytes());
    pack.extend_from_slice(&3u32.to_le_bytes());
    pack.extend_from_slice(&2u32.to_le_bytes());
    pack.extend_from_slice(b"ABCDE");

    let sub = SubPack::parse(&pack)?;
    assert_eq!(sub.entries(), &[b"ABC".as_slice(), b"DE".as_slice()]);
    assert!(matches!(
        SubPack::parse(&[0u8; 4]),
        Err(NdsError::TooManyEntries { .. })
    ));
    Ok(())
}

#[test]
fn region_profiles_cover_eur_usa_jpn() -> Result<(), NdsError> {
    for (game_code, region, located) in [
        (*b"AJRP", Region::Eur, true),
        (*b"AJRE", Region::Usa, false),
        (*b"AJRJ", Region::Jpn, false),
    ] {
        let profile = RegionProfile::from_game_code(game_code)?;
        assert_eq!(profile.region, region);
        assert_eq!(profile.skill_bonuses.is_some(), located);
    }
    assert_eq!(RegionProfile::message_suffix(Language::French), "binF");
    assert_eq!(RegionProfile::event_suffix(Language::English), "evt");
    Ok(())
}

#[test]
#[ignore = "requires a EUR ROM in PLAYDQMJ1_ROM_EUR"]
fn validates_real_eur_rom() -> Result<(), Box<dyn std::error::Error>> {
    let bytes = read_eur()?;
    let rom = Rom::parse(&bytes)?;
    assert_eq!(rom.header().title_str(), "DQM:JOKER");
    assert_eq!(rom.header().game_code_str(), "AJRP");
    assert_eq!(rom.header().logo_crc16, 0xCF56);
    assert_eq!(rom.header().header_crc16, 0x422F);
    assert_eq!(rom.profile().region, Region::Eur);
    assert_eq!(rom.nitrofs().fat().len(), 3_848);
    assert_eq!(rom.nitrofs().entries().len(), 3_845);
    assert_eq!(rom.arm9_overlays().len(), 3);
    assert_eq!(rom.arm7_overlays().len(), 0);
    assert!(rom.banner()?.is_some());
    let location = rom.profile().skill_bonuses.ok_or("no skill bonuses")?;
    let bonuses = rom.arm9_table(location)?;
    assert_eq!(bonuses.len(), 24);
    for row in bonuses.chunks(12) {
        assert_eq!((row[0], row[11]), (0, 0));
        assert!(row[..11].is_sorted_by(|low, high| low < high));
    }

    let mut fpk_count = 0usize;
    for entry in rom.nitrofs().entries() {
        let data = rom.nitrofs().file_by_id(usize::from(entry.file_id))?;
        if data.starts_with(b"FPK\0") {
            let archive = FpkArchive::parse(data)?;
            assert_ne!(archive.entries(), []);
            fpk_count += 1;
        }
    }
    assert_eq!(fpk_count, 550);
    Ok(())
}

#[test]
fn rom_digest_is_sha256_in_one_shot_and_streaming() {
    let expected = [
        0xba, 0x78, 0x16, 0xbf, 0x8f, 0x01, 0xcf, 0xea, 0x41, 0x41, 0x40, 0xde, 0x5d, 0xae, 0x22,
        0x23, 0xb0, 0x03, 0x61, 0xa3, 0x96, 0x17, 0x7a, 0x9c, 0xb4, 0x10, 0xff, 0x61, 0xf2, 0x00,
        0x15, 0xad,
    ];
    assert_eq!(sha256(b"abc"), expected);
    let mut hasher = RomHasher::new();
    hasher.update(b"a");
    hasher.update(b"bc");
    assert_eq!(hasher.finalize(), expected);
}

#[test]
fn rom_index_from_separate_tables_matches_full_parse() -> Result<(), NdsError> {
    let bytes = build_synthetic_rom(*b"AJRP");
    let full = RomIndex::parse(&bytes)?;
    let header = Header::parse(bytes.get(..HEADER_READ_LEN).unwrap_or_default())?;
    let layout = RomLayout::of(&header);
    let region = |range: TableRange| -> Vec<u8> {
        let start = range.offset as usize;
        bytes
            .get(start..start + range.size as usize)
            .map_or_else(Vec::new, <[u8]>::to_vec)
    };
    let (fnt, fat) = (region(layout.fnt), region(layout.fat));
    let (ovt9, ovt7) = (region(layout.arm9_overlay), region(layout.arm7_overlay));
    let tables = RomTables {
        fnt: &fnt,
        fat: &fat,
        arm9_overlay: &ovt9,
        arm7_overlay: &ovt7,
    };
    let split = RomIndex::from_tables(header, &tables, bytes.len())?;
    assert_eq!(split, full);
    let entry = split.entry_by_path("dwc/u.bin").map(|e| e.file_id);
    let range = split.file_range(usize::from(entry.unwrap_or(u16::MAX)))?;
    assert_eq!(
        bytes.get(range.start as usize..range.end as usize),
        Some(b"DWC!".as_slice())
    );
    let rom = Rom::with_index(&bytes, split)?;
    assert_eq!(rom.into_index(), full);
    Ok(())
}

#[test]
fn rom_index_rejects_data_of_another_length() -> Result<(), NdsError> {
    let bytes = build_synthetic_rom(*b"AJRP");
    let index = RomIndex::parse(&bytes)?;
    let shorter = bytes.get(..bytes.len() - 1).unwrap_or_default();
    assert_eq!(
        Rom::with_index(shorter, index).err(),
        Some(NdsError::Truncated {
            expected: bytes.len(),
            actual: bytes.len() - 1,
        })
    );
    Ok(())
}

#[test]
fn rom_index_rejects_fat_entries_beyond_the_declared_length() -> Result<(), NdsError> {
    let bytes = build_synthetic_rom(*b"AJRP");
    let header = Header::parse(&bytes)?;
    let tables = RomTables::slice(&bytes, &RomLayout::of(&header))?;
    let result = RomIndex::from_tables(header, &tables, 0x0900);
    assert!(matches!(result, Err(NdsError::EntryOutOfBounds { .. })));
    Ok(())
}

#[test]
#[ignore = "requires a EUR ROM in PLAYDQMJ1_ROM_EUR"]
fn real_eur_rom_index_matches_borrowed_parse() -> Result<(), Box<dyn std::error::Error>> {
    let bytes = read_eur()?;
    let index = RomIndex::parse(&bytes)?;
    assert_eq!(index.entries().len(), 3_845);
    assert_eq!(index.nitro().fat().len(), 3_848);
    assert_eq!(Rom::parse(&bytes)?.into_index(), index);
    Ok(())
}
