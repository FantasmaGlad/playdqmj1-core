mod rom;

use playdqmj1_formats::interface::{
    BattleFigures, CellBank, ConsoleScreen, Font, GlyphWidths, Portrait, SignHeight, TileImage,
};
use playdqmj1_formats::staging::effect::EFFECT_ACTIONS;
use playdqmj1_formats::staging::{
    BattleLooks, CodeImage, EffectCue, EffectPhase, EffectTable, HandOver, WhipEffectTable,
};
use playdqmj1_formats::tables::monster::MonsterSpeciesTable;
use playdqmj1_nds::{Arm9Table, Rom, SubPack};

type Fault = Box<dyn std::error::Error>;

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

fn file<'a>(rom: &Rom<'a>, name: &str) -> Result<&'a [u8], Fault> {
    let found = rom.nitrofs().file_by_path(name);
    Ok(found.ok_or_else(|| name.to_owned())??)
}

fn playable(rom: &Rom<'_>) -> Result<Vec<u16>, Fault> {
    let table = MonsterSpeciesTable::parse(file(rom, "EnmyKindTbl.bin")?)?;
    let numbered = (0..).zip(table.iter());
    let playable = numbered.filter(|(_, species)| species.library_number() != 0);
    Ok(playable.map(|(id, _)| id).collect())
}

fn cue_bytes(cue: EffectCue) -> [u8; 7] {
    let sound = |number: Option<u8>| number.unwrap_or(0xFF);
    let (sequence, stream) = (sound(cue.sequence), sound(cue.stream));
    let EffectCue {
        posture,
        motion,
        effect,
        camera,
        ..
    } = cue;
    [posture, motion, effect, camera, sequence, stream, 0]
}

#[test]
#[ignore = "requires a EUR ROM in PLAYDQMJ1_ROM_EUR"]
fn the_effects_of_the_rom_are_read_whole() -> Result<(), Fault> {
    let bytes = rom::read_eur()?;
    let rom = Rom::parse(&bytes)?;
    let (raw, whips) = (
        file(&rom, "BtlEfcTbl.bin")?,
        file(&rom, "BtlEfcTblWhip.bin")?,
    );
    let table = EffectTable::parse(raw)?;
    let whip_table = WhipEffectTable::parse(whips)?;
    let (mut read, mut read_whips) = (Vec::new(), Vec::new());
    for phase in PHASES {
        for foe in [false, true] {
            let actions = (0..=u8::MAX).map(|action| table.cue(phase, foe, action));
            read.extend(actions.flat_map(cue_bytes));
            read_whips.extend(cue_bytes(whip_table.cue(phase, foe)));
        }
    }
    assert_eq!(read, raw);
    assert_eq!(read_whips, whips);
    assert_eq!(read.len(), PHASES.len() * 2 * EFFECT_ACTIONS * 7);

    let seen = [
        (0, EffectPhase::Launch),
        (0, EffectPhase::Blow),
        (72, EffectPhase::Launch),
    ];
    let seen = seen.map(|(action, phase)| {
        let cue = table.cue(phase, false, action);
        (cue.posture, cue.effect, cue.camera)
    });
    assert_eq!(seen, [(3, 132, 8), (8, 218, 0), (6, 95, 1)]);
    Ok(())
}

#[test]
#[ignore = "requires a EUR ROM in PLAYDQMJ1_ROM_EUR"]
fn every_playable_species_has_a_model_five_postures_and_a_portrait() -> Result<(), Fault> {
    let bytes = rom::read_eur()?;
    let rom = Rom::parse(&bytes)?;
    let looks = BattleLooks::parse(
        file(&rom, "BtlChrTbl.bin")?,
        file(&rom, "ModelTbl.bin")?,
        file(&rom, "MotionTbl.bin")?,
        file(&rom, "BtlChrTimeTbl.bin")?,
    )?;
    assert_eq!(looks.len(), 389);
    let species = playable(&rom)?;
    assert_eq!(species.len(), 210);
    for id in species {
        let look = looks.species(id).ok_or_else(|| format!("look {id}"))?;
        file(&rom, &format!("{}.nsbmd", look.model))?;
        assert_eq!(look.postures.iter().flatten().count(), 5, "species {id}");
        for posture in look.postures.iter().flatten() {
            file(&rom, &format!("{posture}.nsbca"))?;
        }
        for posture in 1..=3 {
            let hand_over = looks.hand_over(id, posture);
            assert!(
                matches!(hand_over, Some(HandOver::AtFrameFx32(1..))),
                "{id}"
            );
        }
        let part = |kind| file(&rom, &format!("sd_{id:04x}.{kind}"));
        Portrait::parse(part("dma")?, part("pal")?)?;
    }
    let hero = looks.hero().ok_or("hero")?;
    assert_eq!(hero.postures.iter().flatten().count(), 11);
    assert_eq!((1..36).filter_map(|model| looks.master(model)).count(), 35);
    Ok(())
}

#[test]
#[ignore = "requires a EUR ROM in PLAYDQMJ1_ROM_EUR"]
fn every_scenery_named_by_the_battle_code_has_its_model() -> Result<(), Fault> {
    let bytes = rom::read_eur()?;
    let rom = Rom::parse(&bytes)?;
    let overlay = rom.arm9_overlays().get(1).ok_or("overlay 1")?;
    let image = CodeImage {
        address: overlay.ram_address,
        bytes: rom.overlay_bytes(overlay)?,
    };
    let sceneries = image.sceneries(0x0221_9DEC, 55)?;
    let drawn = image.scenery_names(0x0221_9FA4, 72)?;
    let names = sceneries.iter().flat_map(|place| [place.day, place.night]);
    let names: Vec<_> = names.chain(drawn.iter().copied()).collect();
    for name in &names {
        file(&rom, &format!("{name}.nsbmd"))?;
    }
    assert_eq!(names.len(), 182);
    assert_eq!(sceneries.iter().filter(|p| p.day != p.night).count(), 20);
    let listed = |name: &&str| sceneries.iter().any(|p| [p.day, p.night].contains(name));
    assert!(drawn.iter().all(listed));
    Ok(())
}

fn check_bank(bank: &CellBank<'_>, tiles: usize) -> [usize; 4] {
    let cells = (0..bank.cell_count()).filter_map(|cell| bank.cell(cell));
    let parts: Vec<_> = cells.flatten().collect();
    assert!(parts.iter().all(|part| usize::from(part.tile) < tiles));
    let animations = (0..bank.animation_count()).filter_map(|at| bank.animation(at));
    let frames = animations.map(|animation| animation.len()).sum();
    [
        bank.cell_count(),
        parts.len(),
        bank.animation_count(),
        frames,
    ]
}

#[test]
#[ignore = "requires a EUR ROM in PLAYDQMJ1_ROM_EUR"]
fn the_screens_of_the_battle_are_read_in_five_languages() -> Result<(), Fault> {
    let bytes = rom::read_eur()?;
    let rom = Rom::parse(&bytes)?;
    for language in ["E", "F", "D", "I", "S"] {
        let pack = SubPack::parse(file(&rom, &format!("console_data_{language}.bin"))?)?;
        let screen = ConsoleScreen::parse(pack.entries())?;
        assert_eq!(screen.stamps.map(|sheet| sheet.len()), [1, 20, 6, 1]);
        assert_eq!(screen.palette.color_count(), 256);
        assert_eq!(screen.background.entry_count(), 1_024);
        assert_eq!(
            check_bank(&screen.sprites, screen.sprite_tiles.tile_count()),
            [134, if language == "F" { 180 } else { 178 }, 20, 55]
        );
    }
    let pack = SubPack::parse(file(&rom, "btl_data.bin")?)?;
    let figures = BattleFigures::parse(pack.entries())?;
    let counts = check_bank(&figures.sprites, figures.tiles.tile_count());
    assert_eq!(counts, [42, 109, 1, 0]);
    Ok(())
}

fn shifted(sign: &TileImage<'_>, by: usize) -> Vec<Option<u8>> {
    let columns = |y| (0..8).map(move |x| (x, y));
    let pixels = (0..sign.height()).flat_map(columns);
    let ink = |x| (6..=9).contains(&x);
    pixels
        .map(|(x, y)| sign.color_index(x + by, y).filter(|&color| ink(color)))
        .collect()
}

#[test]
#[ignore = "requires a EUR ROM in PLAYDQMJ1_ROM_EUR"]
fn the_fonts_draw_the_signs_the_text_table_names() -> Result<(), Fault> {
    let bytes = rom::read_eur()?;
    let rom = Rom::parse(&bytes)?;
    let slice = |ram_address, len: usize| {
        let len = u32::try_from(len)?;
        Ok::<_, Fault>(rom.arm9_table(Arm9Table { ram_address, len })?)
    };
    let small = Font::byte_len(SignHeight::One);
    for address in [0x0206_E234, 0x0206_FC34] {
        Font::parse(slice(address, small)?, SignHeight::One)?;
    }
    let tall = slice(0x0207_1634, Font::byte_len(SignHeight::Two))?;
    let tall = Font::parse(tall, SignHeight::Two)?;
    for (usual, variant, by) in [
        (0x70, 0xC9, 2),
        (0x71, 0xCE, 2),
        (0xB0, 0x95, 3),
        (0x97, 0xAA, 0),
    ] {
        let signs = tall.sign(usual).zip(tall.sign(variant));
        let (usual, variant) = signs.ok_or("sign")?;
        assert_eq!(shifted(&usual, 0), shifted(&variant, by));
    }
    let widths = [0x0207_5D80, 0x0207_5E50].map(|address| slice(address, 208));
    for widths in widths {
        let widths = GlyphWidths::parse(widths?)?;
        assert_eq!(
            [0x70, 0xC9, 0xCF].map(|code| widths.advance(code)),
            [2, 4, 0]
        );
    }
    Ok(())
}
