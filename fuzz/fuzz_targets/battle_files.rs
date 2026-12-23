#![no_main]

use std::hint::black_box;

use libfuzzer_sys::fuzz_target;
use playdqmj1_core::formats::interface::image::{PORTRAIT_BYTES, PORTRAIT_PALETTE_BYTES};
use playdqmj1_core::formats::interface::{
    BattleFigures, CellBank, ConsoleScreen, Font, GlyphWidths, Portrait, SignHeight, StampSheet,
    TileImage,
};
use playdqmj1_core::formats::staging::effect::{
    EFFECT_CUE_SIZE, EFFECT_TABLE_LEN, EffectPhase, EffectTable, WHIP_EFFECT_TABLE_LEN,
    WhipEffectTable,
};
use playdqmj1_core::formats::staging::{
    BattleLooks, CameraPath, CodeImage, EdgeMarking, Lighting, NameList,
};

const PHASES: [EffectPhase; 9] = [
    EffectPhase::Launch,
    EffectPhase::Blow,
    EffectPhase::CriticalBlow,
    EffectPhase::Aftermath,
    EffectPhase::FirstVariant,
    EffectPhase::SecondVariant,
    EffectPhase::ItemLaunch,
    EffectPhase::ItemOnAlly,
    EffectPhase::ItemOnFoe,
];

fn repeated(data: &[u8], len: usize) -> Vec<u8> {
    data.iter().copied().cycle().take(len).collect()
}

fn fuzz_effects(seed: u8, data: &[u8]) {
    let mut bytes = repeated(data, EFFECT_TABLE_LEN);
    if seed & 1 == 0 {
        for cue in bytes.as_chunks_mut::<EFFECT_CUE_SIZE>().0 {
            cue[0] %= 16;
            cue[1] %= 14;
            cue[2] %= 235;
            cue[3] %= 15;
        }
    }
    let valid = |cues: &[u8]| {
        let mut cues = cues.as_chunks::<EFFECT_CUE_SIZE>().0.iter();
        cues.all(|cue| cue[0] < 16 && cue[1] < 14 && cue[2] < 235 && cue[3] < 15)
    };
    let whips = &bytes[..WHIP_EFFECT_TABLE_LEN];
    let table = EffectTable::parse(&bytes);
    let whip_table = WhipEffectTable::parse(whips);
    assert_eq!(table.is_ok(), valid(&bytes));
    assert_eq!(whip_table.is_ok(), valid(whips));
    for (block, phase) in PHASES.into_iter().enumerate() {
        let foe = seed & 2 != 0;
        let block = block * 2 + usize::from(foe);
        if let Ok(table) = &table {
            let raw = &bytes[(block * 256 + usize::from(seed)) * EFFECT_CUE_SIZE..];
            let cue = table.cue(phase, foe, seed);
            assert_eq!([cue.posture, cue.motion, cue.effect, cue.camera], raw[..4]);
            assert_eq!(cue.sequence.unwrap_or(0xFF), raw[4]);
            assert_eq!(cue.stream.unwrap_or(0xFF), raw[5]);
        }
        if let Ok(table) = &whip_table {
            assert_eq!(
                table.cue(phase, foe).posture,
                whips[block * EFFECT_CUE_SIZE]
            );
        }
    }
}

fn fuzz_looks(seed: u8, data: &[u8]) {
    let _ = BattleLooks::parse(data, data, data, data);
    let ascii: Vec<u8> = data.iter().map(|byte| byte & 0x7F).collect();
    let (models, motions) = (repeated(&ascii, 12 * 5), repeated(&ascii, 16 * 5));
    let mut looks = repeated(data, 26 * 40);
    for rank in looks.as_chunks_mut::<2>().0 {
        *rank = [rank[0] % (5 + (seed >> 7)), 0];
    }
    let times = repeated(data, 12 * 3);
    let ranks = looks.as_chunks::<2>().0;
    let inside = ranks
        .iter()
        .enumerate()
        .all(|(at, rank)| at % 13 == 0 || rank[0] < 5);
    let table = BattleLooks::parse(&looks, &models, &motions, &times);
    assert_eq!(table.is_ok(), inside);
    let Ok(table) = table else {
        return;
    };
    let names = NameList::<12>::parse("models", &models).ok();
    for species in [0, 1, 2, 3, u16::MAX] {
        let model = looks.get((37 + usize::from(species)) * 26 + 2);
        let model = model.and_then(|&rank| names.as_ref()?.get(usize::from(rank)));
        let model = model.filter(|name| !name.is_empty());
        assert_eq!(table.species(species).map(|look| look.model), model);
        for posture in [0, 1, 3, 4, usize::MAX] {
            let known = species < 3 && (1..=3).contains(&posture);
            assert_eq!(table.hand_over(species, posture).is_some(), known);
        }
    }
    assert_eq!(table.master(36), None);
    black_box(table.hero());
}

fn fuzz_sceneries(seed: u8, data: &[u8]) {
    let image = CodeImage {
        address: u32::from(seed) << 24,
        bytes: data,
    };
    let mut patched = data.to_vec();
    for pointer in patched.as_chunks_mut::<4>().0.iter_mut().take(4) {
        pointer[1..].copy_from_slice(&[0, 0, seed]);
    }
    let patched = CodeImage {
        address: u32::from(seed) << 24,
        bytes: &patched,
    };
    for image in [image, patched] {
        for count in [0, 1, 4, usize::from(seed), usize::MAX] {
            if let Ok(names) = image.scenery_names(image.address, count) {
                assert_eq!(names.len(), count);
                assert!(names.iter().all(|name| (1..8).contains(&name.len())));
            }
            if let Ok(places) = image.sceneries(image.address, count) {
                assert_eq!(places.len(), count);
            }
        }
    }
}

fn fuzz_portrait(seed: u8, bytes: &[u8]) {
    let (tiles, rest) = bytes.split_at(PORTRAIT_BYTES);
    let colors = &rest[..PORTRAIT_PALETTE_BYTES];
    let portrait = Portrait::parse(tiles, colors).expect("both parts have their size");
    assert_eq!((portrait.image.width(), portrait.image.height()), (24, 24));
    assert_eq!(portrait.image.color_index(0, 0), Some(tiles[0] & 15));
    assert_eq!(portrait.image.color_index(23, 23), Some(tiles[287] >> 4));
    assert_eq!(portrait.palette.color_count(), 16);
    let cut = usize::from(seed);
    assert!(Portrait::parse(&tiles[..cut], colors).is_err());
    assert_eq!(
        Portrait::parse(tiles, &rest[..cut]).is_ok(),
        cut == PORTRAIT_PALETTE_BYTES
    );
}

fn fuzz_images(seed: u8, data: &[u8]) {
    let columns = usize::from(seed & 7);
    if let Ok(image) = TileImage::parse(data, columns) {
        assert_eq!(image.width() * image.height(), data.len() * 2);
        let last = (image.width() - 1, image.height() - 1);
        assert_eq!(
            image.color_index(last.0, last.1),
            Some(data[data.len() - 1] >> 4)
        );
        assert_eq!(image.color_index(0, 0), Some(data[0] & 15));
        assert_eq!(image.color_index(last.0 + 1, 0), None);
        assert_eq!(image.color_index(0, last.1 + 1), None);
    }
    let bytes = repeated(data, 208 * 64);
    fuzz_portrait(seed, &bytes);
    for (height, sign) in [(SignHeight::One, 32), (SignHeight::Two, 64)] {
        let font = Font::parse(&bytes[..208 * sign], height).ok();
        let first = font.and_then(|font| font.sign(seed)?.color_index(0, 0));
        let written = bytes[..208 * sign].get(usize::from(seed) * sign);
        assert_eq!(first, written.map(|pair| pair & 15));
    }
    let widths = GlyphWidths::parse(&bytes[..208]).ok();
    black_box(widths.map(|widths| widths.advance(seed)));
}

fn walk_bank(bank: &CellBank<'_>) {
    for cell in 0..bank.cell_count() {
        assert!(bank.cell(cell).is_some());
        black_box(bank.cell(cell).into_iter().flatten().count());
    }
    for index in 0..bank.animation_count() {
        let animation = bank.animation(index);
        assert!(animation.is_some());
        if let Some(animation) = animation {
            let frames = (0..animation.len()).filter_map(|at| animation.frame(at));
            let cells: Vec<_> = frames.map(|frame| usize::from(frame.cell)).collect();
            assert_eq!(cells.len(), animation.len());
            assert!(cells.iter().all(|&cell| cell < bank.cell_count()));
        }
    }
    assert!(bank.cell(bank.cell_count()).is_none());
    assert!(bank.animation(bank.animation_count()).is_none());
}

fn fuzz_sheets(seed: u8, data: &[u8]) {
    if let Ok(sheet) = StampSheet::parse(data) {
        for index in 0..sheet.len() {
            let stamp = sheet.get(index);
            let size = stamp.map(|stamp| (stamp.columns(), stamp.rows()));
            assert!(size.is_some_and(|(columns, rows)| columns * rows > 0));
            let corner = |right, down| {
                let (columns, rows) = size?;
                stamp?.entry(columns - 1 + right, rows - 1 + down)
            };
            assert!(corner(0, 0).is_some());
            assert_eq!((corner(1, 0), corner(0, 1)), (None, None));
        }
        assert_eq!(sheet.get(sheet.len()), None);
    }
    if let Ok(bank) = CellBank::parse(data) {
        walk_bank(&bank);
    }
    let (left, right) = data.split_at(usize::from(seed) % data.len());
    let mut parts = [left; 13];
    parts[6..10].fill(right);
    parts[12] = right;
    let _ = ConsoleScreen::parse(&parts);
    let _ = BattleFigures::parse(&[left, left, right]);
}

fn fuzz_camera(seed: u8, data: &[u8]) {
    let mut bytes = data.to_vec();
    if seed & 1 == 0 {
        let frames = u32::from(seed >> 4);
        let head = [frames, 16, 16 + frames * 12].map(u32::to_le_bytes);
        bytes.splice(..0, [*b"CAN\0", head[0], head[1], head[2]].concat());
    }
    let Ok(path) = CameraPath::parse(&bytes) else {
        return;
    };
    let word = |at: usize| i32::from_le_bytes(std::array::from_fn(|byte| bytes[at + byte]));
    let start = |at: usize| usize::try_from(word(at)).unwrap_or(usize::MAX);
    assert_eq!((path.len(), path.is_empty()), (start(4), false));
    for index in 0..path.len() {
        let point = |list: usize| [0, 4, 8].map(|axis| word(start(list) + index * 12 + axis));
        let frame = path.frame(index).expect("a counted frame is read");
        assert_eq!((frame.eye_fx32, frame.target_fx32), (point(8), point(12)));
    }
    assert_eq!(path.frame(path.len()), None);
    assert_eq!(path.frame(usize::MAX), None);
}

fn fuzz_lighting(seed: u8, data: &[u8]) {
    let _ = Lighting::parse(data);
    let mut bytes = repeated(data, 136);
    bytes[..4].copy_from_slice(b"SCN\0");
    if seed & 1 == 0 {
        for light in bytes[4..0x44].as_chunks_mut::<16>().0 {
            for axis in light[..12].as_chunks_mut::<4>().0 {
                let value = i16::from_le_bytes([axis[0], axis[1]]);
                *axis = i32::from(value).to_le_bytes();
            }
            light[12..15].iter_mut().for_each(|channel| *channel &= 31);
        }
        bytes[0x44..0x48].iter_mut().for_each(|color| *color &= 31);
        bytes[0x49] &= 0x7F;
        bytes[0x4A..0x4C].fill(0);
        bytes[0x4C] &= 15;
        bytes[0x4D..0x50].fill(0);
        bytes[0x50] &= 1;
        bytes[0x54..0x74].iter_mut().for_each(|step| *step &= 0x7F);
        for color in bytes[0x74..0x84].as_chunks_mut::<2>().0 {
            color[1] &= 0x7F;
        }
        assert!(Lighting::parse(&bytes).is_ok());
    }
    let Ok(lighting) = Lighting::parse(&bytes) else {
        return;
    };
    for (rank, light) in lighting.lights.iter().enumerate() {
        assert_eq!(light.is_some(), bytes[4 + rank * 16 + 15] != 0);
        let direction = light.map_or([0; 3], |light| light.direction_fx16);
        assert!(direction.iter().all(|axis| (-4_096..4_096).contains(axis)));
        let square: i64 = direction.iter().map(|&axis| i64::from(axis).pow(2)).sum();
        assert!(square.isqrt() <= 4_100);
    }
    assert_eq!(lighting.fog.is_some(), bytes[0x51] != 0);
    match lighting.edges {
        EdgeMarking::Unchanged => assert_eq!(bytes[0x85], 0),
        EdgeMarking::Off => assert!(bytes[0x85] != 0 && bytes[0x84] == 0),
        EdgeMarking::Colors(_) => assert!(bytes[0x85] != 0 && bytes[0x84] != 0),
    }
    if let Some(fog) = lighting.fog {
        assert!(fog.offset <= 0x7FFF && fog.slope <= 15);
        assert_eq!(fog.densities, bytes[0x54..0x74]);
    }
}

fuzz_target!(|data: &[u8]| {
    let [target, seed, body @ ..] = data else {
        return;
    };
    if body.is_empty() {
        return;
    }
    match target % 7 {
        0 => fuzz_effects(*seed, body),
        1 => fuzz_looks(*seed, body),
        2 => fuzz_sceneries(*seed, body),
        3 => fuzz_images(*seed, body),
        4 => fuzz_sheets(*seed, body),
        5 => fuzz_camera(*seed, body),
        _ => fuzz_lighting(*seed, body),
    }
});
