use playdqmj1_nds::{
    BattleTables, NdsError, OverlayTable, REGION_PROFILES, Region, Rom, RomIndex, TableRange,
    TextTables,
};

use crate::synthetic::build_synthetic_rom;

const fn table(overlay: u32, ram_address: u32, len: u32) -> OverlayTable {
    OverlayTable {
        overlay,
        ram_address,
        len,
    }
}

#[test]
fn overlay_tables_are_located_by_their_ram_address() -> Result<(), NdsError> {
    let mut bytes = build_synthetic_rom(*b"AJRP");
    bytes[0x0908..0x0910].copy_from_slice(b"overlaid");
    let last = table(5, 0x0218_4B48, 8);
    assert_eq!(Rom::parse(&bytes)?.overlay_table(last)?, b"overlaid");
    assert_eq!(
        RomIndex::parse(&bytes)?.overlay_table(last)?,
        TableRange {
            offset: 0x0908,
            size: 8,
        }
    );
    for outside in [
        table(5, 0x0218_4B48, 9),
        table(5, 0x0218_4B50, 1),
        table(5, 0x0218_4B3F, 1),
        table(5, u32::MAX, 1),
        table(5, 0x0218_4B48, u32::MAX),
        table(0, 0x0218_4B48, 8),
    ] {
        assert_eq!(
            Rom::parse(&bytes)?.overlay_table(outside),
            Err(NdsError::InvalidRange {
                section: "overlay table",
                offset: outside.ram_address as usize,
                size: outside.len as usize,
            }),
            "{outside:?}"
        );
    }
    bytes[0x081F] = 1;
    assert!(Rom::parse(&bytes)?.overlay_table(last).is_err());
    Ok(())
}

#[test]
fn each_region_locates_the_tables_found_in_its_code() {
    let texts = |tables: TextTables| {
        [
            tables.battle_sections,
            tables.name_sections,
            tables.filled_font,
            tables.outlined_font,
            tables.tall_font,
            tables.small_widths,
            tables.tall_widths,
        ]
        .map(|table| (table.ram_address, table.len))
    };
    let battle = |tables: BattleTables| {
        [
            tables.sceneries,
            tables.drawn_sceneries,
            tables.master_item_rules,
            tables.ailment_turns,
        ]
        .map(|table| (table.overlay, table.ram_address, table.len))
    };
    let european_texts = [
        (0x0207_5C68, 24),
        (0x0207_5BC4, 54),
        (0x0206_E234, 6_656),
        (0x0206_FC34, 6_656),
        (0x0207_1634, 13_312),
        (0x0207_5D80, 208),
        (0x0207_5E50, 208),
    ];
    let european_battle = [
        (1, 0x0221_9DEC, 440),
        (1, 0x0221_9FA4, 288),
        (1, 0x0221_B5D8, 28),
        (1, 0x0221_9698, 32),
    ];
    let japanese_battle = [
        (1, 0x0223_A9F4, 440),
        (1, 0x0223_A8D4, 288),
        (1, 0x0223_BEEC, 28),
        (1, 0x0223_9328, 32),
    ];
    let located = REGION_PROFILES.iter().map(|profile| {
        let texts = profile.texts.map(texts);
        (profile.region, texts, profile.battle.map(battle))
    });
    assert_eq!(
        located.collect::<Vec<_>>(),
        [
            (Region::Eur, Some(european_texts), Some(european_battle)),
            (Region::Usa, None, None),
            (Region::Jpn, None, Some(japanese_battle)),
        ]
    );
}
