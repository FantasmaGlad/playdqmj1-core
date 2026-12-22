#![no_main]

use std::collections::HashMap;
use std::hint::black_box;
use std::ptr;

use libfuzzer_sys::fuzz_target;
use playdqmj1_core::nds::banner::BANNER_V1_SIZE;
use playdqmj1_core::nds::nitrofs::{MAX_DIR_DEPTH, ROOT_DIR_ID};
use playdqmj1_core::nds::{
    Arm9Table, Banner, FpkArchive, HEADER_READ_LEN, Header, NitroIndex, Rom, RomIndex, RomLayout,
    RomTables, SubPack, nds_crc16,
};

const GAME_CODES: [&[u8; 4]; 4] = [b"AJRP", b"AJRE", b"AJRJ", b"XXXX"];
const FNT_POINTER: usize = 0x40;
const FAT_POINTER: usize = 0x48;
const OVERLAY_POINTER: usize = 0x50;
const BANNER_POINTER: usize = 0x68;

fn put_u32(out: &mut [u8], at: usize, value: usize) {
    let value = u32::try_from(value).unwrap_or(u32::MAX);
    out[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

fn build_fnt(dirs: &[[u8; 3]], records: &[[u8; 3]]) -> Vec<u8> {
    let mut subtables = Vec::new();
    for &[kind, letter, child] in records {
        match kind & 7 {
            0 => subtables.push(0),
            1 | 2 => {
                subtables.extend_from_slice(&[0x81, letter]);
                subtables.extend_from_slice(&(ROOT_DIR_ID + u16::from(child % 9)).to_le_bytes());
            }
            3 => subtables.push(letter),
            _ => {
                subtables.push(1 + (kind >> 3));
                subtables.resize(subtables.len() + usize::from(1 + (kind >> 3)), letter);
            }
        }
    }
    subtables.push(0);
    let main_len = dirs.len() * 8;
    let mut fnt = vec![0; main_len];
    for (entry, &[low, high, first_id]) in fnt.as_chunks_mut::<8>().0.iter_mut().zip(dirs) {
        let start = usize::from(u16::from_le_bytes([low, high])) % subtables.len();
        put_u32(entry, 0, main_len + start);
        entry[4] = first_id;
    }
    fnt[6] = dirs.len().to_le_bytes()[0];
    fnt[7] = dirs[0][2] & 0x20;
    fnt.extend_from_slice(&subtables);
    fnt
}

fn build_fat(count: usize, seeds: &[[u8; 3]]) -> Vec<u8> {
    let mut fat = Vec::new();
    for &[low, high, len] in seeds.iter().cycle().take(count) {
        let start = u32::from(u16::from_le_bytes([low, high]) & 0x0FFF);
        fat.extend_from_slice(&start.to_le_bytes());
        fat.extend_from_slice(&(start + u32::from(len)).to_le_bytes());
    }
    fat
}

fn build_overlays(seeds: &[[u8; 3]]) -> Vec<u8> {
    let mut table = vec![0; seeds.len() * 32];
    for (entry, seed) in table.as_chunks_mut::<32>().0.iter_mut().zip(seeds) {
        entry[24] = seed[0];
        entry[28..31].copy_from_slice(seed);
        entry[31] = seed[0];
    }
    table
}

fn build_banner(seed: [u8; 3]) -> Vec<u8> {
    let mut banner = vec![seed[1]; BANNER_V1_SIZE];
    banner[..2].copy_from_slice(&u16::from(seed[2]).to_le_bytes());
    let crc = nds_crc16(&banner[0x20..]);
    banner[2..4].copy_from_slice(&crc.to_le_bytes());
    banner
}

fn build_rom(head: [u8; 3], fnt: &[u8], fat: &[u8], overlays: &[u8]) -> Vec<u8> {
    let mut rom = vec![0; HEADER_READ_LEN];
    rom[0x0C..0x10].copy_from_slice(GAME_CODES[usize::from(head[0] & 3)]);
    put_u32(&mut rom, 0x20, usize::from(head[1]) << 4);
    put_u32(&mut rom, 0x2C, usize::from(head[2]) << 4);
    put_u32(&mut rom, 0x30, usize::from(head[2]) << 4);
    put_u32(&mut rom, 0x3C, usize::from(head[1]) << 4);
    let sections = [
        (FNT_POINTER, fnt),
        (FAT_POINTER, fat),
        (OVERLAY_POINTER, overlays),
    ];
    for (pointer, section) in sections {
        let start = rom.len();
        put_u32(&mut rom, pointer, start);
        put_u32(&mut rom, pointer + 4, section.len());
        rom.extend_from_slice(section);
    }
    if head[0] & 4 == 0 {
        let start = rom.len();
        put_u32(&mut rom, BANNER_POINTER, start);
        rom.extend_from_slice(&build_banner(head));
    }
    let logo_crc = nds_crc16(&rom[0xC0..0x15C]);
    rom[0x15C..0x15E].copy_from_slice(&logo_crc.to_le_bytes());
    let header_crc = nds_crc16(&rom[..0x15E]);
    rom[0x15E..0x160].copy_from_slice(&header_crc.to_le_bytes());
    rom
}

fn check_index(index: &NitroIndex, fnt: &[u8]) {
    let path_bytes: usize = index.entries().iter().map(|entry| entry.path.len()).sum();
    assert!(path_bytes <= fnt.len() * MAX_DIR_DEPTH);
    let in_root = index.entries().iter().filter(|e| !e.path.contains('/'));
    let root_ids = u16::from_le_bytes([fnt[4], fnt[5]])..=u16::MAX;
    assert!(in_root.zip(root_ids).all(|(entry, id)| entry.file_id == id));
    let last_of: HashMap<_, _> = index.entries().iter().map(|e| (&e.path, e)).collect();
    for entry in index.entries() {
        let found = index.entry_by_path(&entry.path);
        assert!(found.is_some_and(|found| ptr::eq(found, last_of[&entry.path])));
        assert_eq!(
            index.file_range(usize::from(entry.file_id)).as_ref(),
            Ok(&entry.fat)
        );
    }
}

fn check_arm9_table(rom: &Rom<'_>, skip: u32, len: u32) {
    let base = rom.header().arm9.ram_address;
    let table = Arm9Table {
        ram_address: base.wrapping_add(skip),
        len,
    };
    let start = table.ram_address.checked_sub(base);
    let code = rom.arm9().unwrap_or_default();
    let written = start.and_then(|start| code.get(start as usize..)?.get(..len as usize));
    assert_eq!(rom.arm9_table(table).ok(), written);
}

fn check_rom(bytes: &[u8]) {
    let Ok(rom) = Rom::parse(bytes) else {
        return;
    };
    let (arm9, arm7) = (rom.header().arm9, rom.header().arm7);
    for (binary, read) in [(arm9, rom.arm9()), (arm7, rom.arm7())] {
        let start = binary.rom_offset as usize;
        assert_eq!(read, Ok(&bytes[start..start + binary.size as usize]));
    }
    for (skip, len) in [
        (0, arm9.size),
        (1, arm9.size),
        (arm9.size / 2, arm9.size / 3),
        (arm9.size, 1),
        (u32::MAX, 2),
        (1, u32::MAX),
    ] {
        check_arm9_table(&rom, skip, len);
    }
    let _ = rom.banner();
    black_box(rom.header().capacity_bytes());
    for overlay in rom.arm9_overlays() {
        assert!(rom.overlay_bytes(overlay).is_ok());
        black_box((overlay.is_compressed(), overlay.compressed_size()));
    }
    for entry in rom.nitrofs().entries() {
        assert!(matches!(
            rom.nitrofs().file_by_path(&entry.path),
            Some(Ok(_))
        ));
    }
    let fnt = rom.header().fnt;
    let fnt = &bytes[fnt.offset as usize..][..fnt.size as usize];
    check_index(rom.nitrofs().index(), fnt);
    let split = Header::parse(&bytes[..HEADER_READ_LEN]).and_then(|header| {
        let tables = RomTables::slice(bytes, &RomLayout::of(&header))?;
        RomIndex::from_tables(header, &tables, bytes.len())
    });
    assert_eq!(split, Ok(rom.into_index()));
}

fn check_built_rom(data: &[u8]) {
    let ([head, sizes, seeds @ ..], _) = data.as_chunks::<3>() else {
        return;
    };
    let dir_count = 1 + usize::from(sizes[0] & 7);
    let Some((dirs, records)) = seeds.split_at_checked(dir_count) else {
        return;
    };
    let fnt = build_fnt(dirs, records);
    let fat = build_fat(usize::from(sizes[1]), seeds);
    let overlays = build_overlays(&seeds[..usize::from(sizes[2] & 3).min(seeds.len())]);
    if let Ok(index) = NitroIndex::from_tables(&fnt, &fat, 0x1100) {
        check_index(&index, &fnt);
    }
    check_rom(&build_rom(*head, &fnt, &fat, &overlays));
}

fuzz_target!(|data: &[u8]| {
    let _ = Header::parse(data);
    let _ = Banner::parse(data, 0);
    let _ = FpkArchive::parse(data);
    let _ = SubPack::parse(data);
    check_rom(data);
    if let Some((fat, fnt)) = data.split_at_checked(16) {
        let _ = NitroIndex::from_tables(fnt, fat, usize::MAX);
    }
    check_built_rom(data);
});
