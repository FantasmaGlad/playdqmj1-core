use playdqmj1_formats::FormatError;
use playdqmj1_formats::g2d::nscr::ScreenEntry;
use playdqmj1_formats::interface::cell::{MAX_CELL_ANIMATIONS, MAX_CELLS};
use playdqmj1_formats::interface::{
    AnimationFrame, BattleFigures, CellBank, CellPart, ConsoleScreen, Font, GlyphWidths, Portrait,
    SignHeight, StampSheet, TileImage,
};

fn halves(values: &[u16]) -> Vec<u8> {
    values
        .iter()
        .flat_map(|value| value.to_le_bytes())
        .collect()
}

#[test]
fn an_image_reads_its_tiles_row_by_row() -> Result<(), FormatError> {
    let mut tiles = [0; 6 * 32];
    tiles[0] = 0x21;
    tiles[32 + 31] = 0x43;
    tiles[5 * 32 + 4] = 0x65;
    let image = TileImage::parse(&tiles, 2)?;
    assert_eq!((image.width(), image.height()), (16, 24));
    let read = [(0, 0), (1, 0), (14, 7), (15, 7), (8, 17), (9, 17), (2, 0)];
    let colors = read.map(|(x, y)| image.color_index(x, y));
    assert_eq!(colors, [1, 2, 3, 4, 5, 6, 0].map(Some));
    assert_eq!(image.color_index(16, 0), None);
    assert_eq!(image.color_index(0, 24), None);
    for (len, columns) in [(0, 1), (31, 1), (32, 2), (32, 0), (32, usize::MAX)] {
        assert!(matches!(
            TileImage::parse(&tiles[..len], columns),
            Err(FormatError::InvalidAlignment { size, .. }) if size == len
        ));
    }
    Ok(())
}

#[test]
fn a_portrait_is_three_tiles_wide() -> Result<(), FormatError> {
    let mut tiles = [0; 288];
    tiles[3 * 32] = 7;
    let portrait = Portrait::parse(&tiles, &[0x1F; 32])?;
    assert_eq!((portrait.image.width(), portrait.image.height()), (24, 24));
    assert_eq!(portrait.image.color_index(0, 8), Some(7));
    assert_eq!(portrait.palette.color_count(), 16);
    for (tiles, palette) in [(287, 32), (288, 30)] {
        assert!(matches!(
            Portrait::parse(&[0; 288][..tiles], &[0; 32][..palette]),
            Err(FormatError::InvalidLength { .. })
        ));
    }
    Ok(())
}

#[test]
fn a_font_gives_the_sign_and_the_width_of_each_code() -> Result<(), FormatError> {
    let mut tall = vec![0; 208 * 64];
    tall[3 * 64 + 32] = 9;
    let font = Font::parse(&tall, SignHeight::Two)?;
    let sign = font.sign(3);
    assert_eq!(
        sign.map(|sign| (sign.width(), sign.height())),
        Some((8, 16))
    );
    assert_eq!(sign.and_then(|sign| sign.color_index(0, 8)), Some(9));
    assert!(font.sign(0xCF).is_some());
    assert_eq!(font.sign(0xD0), None);
    assert!(matches!(
        Font::parse(&tall, SignHeight::One),
        Err(FormatError::InvalidLength {
            expected: 6_656,
            ..
        })
    ));
    let mut widths = [5; 208];
    widths[0xCF] = 0;
    let widths = GlyphWidths::parse(&widths)?;
    let advances = [0, 0xCF, 0xD0, 0xD1, 0xFF].map(|code| widths.advance(code));
    assert_eq!(advances, [5, 0, 8, 0, 0]);
    assert!(GlyphWidths::parse(&[0; 207]).is_err());
    Ok(())
}

#[test]
fn a_stamp_is_a_small_screen() -> Result<(), FormatError> {
    let sheet = halves(&[2, 6, 12, 0x0102, 0x1001, 0x2402, 0x0201, 3, 4]);
    let stamps = StampSheet::parse(&sheet)?;
    assert_eq!((stamps.len(), stamps.is_empty()), (2, false));
    let size = |at| stamps.get(at).map(|stamp| (stamp.columns(), stamp.rows()));
    assert_eq!([0, 1, 2].map(size), [Some((2, 1)), Some((1, 2)), None]);
    let entry = |at: usize, column, row| stamps.get(at).and_then(|s| s.entry(column, row));
    assert_eq!(entry(0, 1, 0), Some(ScreenEntry::from_raw(0x2402)));
    assert_eq!(entry(1, 0, 1), Some(ScreenEntry::from_raw(4)));
    assert_eq!(entry(1, 1, 0), None);
    assert_eq!(entry(1, 0, 2), None);
    assert_eq!(entry(0, 0, usize::MAX), None);
    for (sheet, offset, size) in [
        (vec![1, 4, 0x0203, 1, 2, 3, 4, 5], 4, 12),
        (vec![1, 4, 0x0200, 1], 4, 0),
        (vec![1, 4, 0x0002, 1, 2], 4, 0),
    ] {
        let fault = FormatError::InvalidBlock {
            format: "stamp sheet",
            offset,
            size,
        };
        assert_eq!(StampSheet::parse(&halves(&sheet)), Err(fault));
    }
    assert!(matches!(
        StampSheet::parse(&halves(&[1, 40])),
        Err(FormatError::Truncated { expected: 42, .. })
    ));
    assert!(matches!(
        StampSheet::parse(&halves(&[257])),
        Err(FormatError::TooManyRecords { count: 257, .. })
    ));
    Ok(())
}

fn bank() -> Vec<u16> {
    vec![
        26, 2, 4, 6, 0, 2, 0x40F8, 0x91FF, 0x50A3, 0x8001, 0x6002, 0x0001, 0xBEEF, 1, 2, 7, 9, 2,
        1, 30, 0, 45,
    ]
}

#[test]
fn a_cell_bank_holds_parts_and_animations() -> Result<(), FormatError> {
    let mut bytes = halves(&bank());
    bytes[4..8].copy_from_slice(&halves(&[4, 6]));
    let bank = CellBank::parse(&bytes)?;
    assert_eq!((bank.cell_count(), bank.animation_count()), (2, 1));
    assert_eq!(bank.cell(0).map(Iterator::count), Some(0));
    let parts: Vec<_> = bank.cell(1).into_iter().flatten().collect();
    let wide = CellPart {
        x: -1,
        y: -8,
        width: 32,
        height: 16,
        flip_x: true,
        flip_y: false,
        tile: 0xA3,
        palette: 5,
    };
    let tall = CellPart {
        x: 2,
        y: 1,
        width: 8,
        height: 32,
        flip_x: false,
        flip_y: true,
        tile: 1,
        palette: 0,
    };
    assert_eq!(parts, [wide, tall]);
    assert!(bank.cell(2).is_none());
    let animation = bank.animation(0);
    assert_eq!(animation.map(|a| (a.header, a.len())), Some(([7, 9], 2)));
    let frames = animation.map(|a| [0, 1, 2].map(|at| a.frame(at)));
    let frame = |cell, duration| Some(AnimationFrame { cell, duration });
    assert_eq!(frames, Some([frame(1, 30), frame(0, 45), None]));
    assert_eq!(bank.animation(1), None);
    Ok(())
}

#[test]
fn a_part_takes_its_size_from_its_shape() -> Result<(), FormatError> {
    let sizes = [
        [(8, 8), (16, 16), (32, 32), (64, 64)],
        [(16, 8), (32, 8), (32, 16), (64, 32)],
        [(8, 16), (8, 32), (16, 32), (32, 64)],
    ];
    for (shape, sizes) in (0u16..).zip(sizes) {
        for (rank, size) in (0u16..).zip(sizes) {
            let bytes = halves(&[14, 1, 2, 1, shape << 14, rank << 14, 0, 0]);
            let bank = CellBank::parse(&bytes)?;
            let part = bank.cell(0).and_then(|mut parts| parts.next());
            assert_eq!(part.map(|part| (part.width, part.height)), Some(size));
        }
    }
    Ok(())
}

#[test]
fn a_cell_bank_that_points_outside_is_refused() {
    let parse = |at: usize, value: u16| {
        let mut values = bank();
        values[at] = value;
        CellBank::parse(&halves(&values)).err()
    };
    assert_eq!(parse(12, 0), None);
    for place in [0xC000, 0x0100, 0x0400, 0x1000, 0x2000] {
        let fault = FormatError::UnknownRecord {
            table: "cell part",
            kind: u32::from(place),
        };
        assert_eq!(parse(6, place), Some(fault));
    }
    let animated = parse(18, 2);
    assert!(matches!(
        animated,
        Some(FormatError::InvalidField {
            field: "animated cell",
            value: 2,
            max: 1,
            ..
        })
    ));
    let outside = Some(FormatError::InvalidBlock {
        format: "cell bank",
        offset: 60,
        size: 0,
    });
    assert_eq!(parse(0, 60), outside);
    assert!(matches!(parse(3, 90), Some(FormatError::Truncated { .. })));
    assert!(matches!(
        parse(5, 20),
        Some(FormatError::InvalidBlock { size: 120, .. })
    ));
    assert!(matches!(
        parse(5, 129),
        Some(FormatError::TooManyRecords { max: 128, .. })
    ));
    assert!(matches!(
        parse(1, 1_025),
        Some(FormatError::TooManyRecords { .. })
    ));
    assert!(matches!(
        parse(17, 3),
        Some(FormatError::InvalidBlock { size: 12, .. })
    ));
    assert!(CellBank::parse(&[0, 0]).is_err());
}

#[test]
fn a_screen_of_the_battle_needs_all_its_parts() -> Result<(), FormatError> {
    let (tile, pair) = ([0; 32], [0; 2]);
    let stamps = halves(&[1, 4, 0x0101, 5]);
    let cells = halves(&[4, 0, 0]);
    let parts: [&[u8]; 13] = [
        &tile, &pair, &pair, &tile, &pair, &tile, &stamps, &stamps, &stamps, &stamps, &tile, &pair,
        &cells,
    ];
    let screen = ConsoleScreen::parse(&parts)?;
    assert_eq!(screen.stamps.map(|sheet| sheet.len()), [1; 4]);
    assert_eq!(screen.sprites.cell_count(), 0);
    let missing = |table, declared, actual| FormatError::InvalidRecordCount {
        table,
        declared,
        actual,
    };
    assert_eq!(
        ConsoleScreen::parse(&parts[..12]),
        Err(missing("console_data", 13, 12))
    );
    for spoiled in 0..13 {
        let mut parts = parts;
        parts[spoiled] = &[0];
        assert!(ConsoleScreen::parse(&parts).is_err(), "part {spoiled}");
    }
    let figures = BattleFigures::parse(&[&tile, &pair, &cells])?;
    assert_eq!(figures.tiles.tile_count(), 1);
    assert_eq!(
        BattleFigures::parse(&parts),
        Err(missing("btl_data", 3, 13))
    );
    Ok(())
}

#[test]
fn a_part_points_to_any_of_the_1024_tiles() -> Result<(), FormatError> {
    let bytes = halves(&[14, 1, 2, 1, 0, 0, 0x0FFF, 0]);
    let bank = CellBank::parse(&bytes)?;
    let part = bank.cell(0).and_then(|mut parts| parts.next());
    assert_eq!(part.map(|part| (part.tile, part.palette)), Some((0x3FF, 0)));
    Ok(())
}

#[test]
fn a_bank_holds_a_bounded_number_of_cells() {
    let with_cells = |count: u16| {
        let mut values = vec![4 + 2 * count + 2, count];
        values.extend(vec![2 * count; usize::from(count)]);
        values.extend([0, 0]);
        CellBank::parse(&halves(&values)).map(|bank| bank.cell_count())
    };
    assert_eq!(with_cells(1_024), Ok(MAX_CELLS));
    assert!(matches!(
        with_cells(1_025),
        Err(FormatError::TooManyRecords {
            count: 1_025,
            max: 1_024,
            ..
        })
    ));
}

#[test]
fn a_bank_holds_a_bounded_number_of_animations() {
    let with_animations = |count: u16| {
        let mut values = vec![4, 0, count];
        values.extend(vec![2 * count; usize::from(count)]);
        values.extend([0, 0, 0]);
        CellBank::parse(&halves(&values)).map(|bank| bank.animation_count())
    };
    assert_eq!(with_animations(1_024), Ok(MAX_CELL_ANIMATIONS));
    assert!(matches!(
        with_animations(1_025),
        Err(FormatError::TooManyRecords {
            count: 1_025,
            max: 1_024,
            ..
        })
    ));
}
