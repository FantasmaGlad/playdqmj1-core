use playdqmj1_nds::nds_crc16;

pub fn build_synthetic_rom(game_code: [u8; 4]) -> Vec<u8> {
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

    rom[0x0800..0x0804].copy_from_slice(&5u32.to_le_bytes());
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

pub fn shared_subtable_fnt(dir_count: u16, dir_name: &str, file_names: &[&str]) -> Vec<u8> {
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

pub fn unit_fat(count: usize) -> Vec<u8> {
    [0, 0, 0, 0, 1, 0, 0, 0].repeat(count)
}
