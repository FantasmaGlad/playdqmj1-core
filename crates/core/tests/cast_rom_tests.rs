use playdqmj1_core::formats::tables::master::{BattleMasterTable, FieldMasterTable};
use playdqmj1_core::formats::tables::monster::{BattleEnemyTable, MonsterSpeciesTable};
use playdqmj1_core::formats::tables::pattern::MasterPatternTable;
use playdqmj1_core::formats::text::MessageTable;
use playdqmj1_core::nds::Rom;
use playdqmj1_core::sim::PrngState;
use playdqmj1_core::sim::cast::{
    BattleCast, BattleKind, DrawnTeam, Gender, LineUp, OpeningAilment,
};

type Fault = Box<dyn std::error::Error>;

const DRAWS_OF_THE_GAME: (usize, u64) = (31_600, 0x5366_64b8_005a_13d3);
const BATTLES_OF_THE_GAME: (usize, usize, u64) = (2_844, 8_514, 0x3e36_4a83_d091_d04a);
const LOADS_OF_THE_GAME: (usize, u64) = (27_296, 0x0a5e_b671_7510_1913);
const GENDERS_OF_THE_GAME: [(Option<Gender>, u64); 4] = [
    (None, 0x3e79_43ce_a087_cac2),
    (Some(Gender::Positive), 0x5f2c_2e12_031d_40f8),
    (Some(Gender::Negative), 0x6d56_e8ff_8476_16ec),
    (Some(Gender::Neutral), 0xf1db_a2c2_cf1e_0ae0),
];
const AILMENT_TURNS: u32 = 0x0221_9698;
const KINDS: [BattleKind; 6] = [
    BattleKind::RovingMaster,
    BattleKind::MasterChallenge,
    BattleKind::MasterEvent,
    BattleKind::Encounter,
    BattleKind::Arena,
    BattleKind::Boss,
];

struct Digest(u64);

impl Digest {
    const fn new() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }

    fn write(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.0 = (self.0 ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
        }
    }

    fn write_halves(&mut self, halves: &[u16]) {
        for half in halves {
            self.write(&half.to_le_bytes());
        }
    }

    fn write_generator(&mut self, prng: PrngState) {
        self.write(&prng.counter.to_le_bytes());
        self.write(&prng.value.to_le_bytes());
    }
}

fn read_eur_rom() -> Result<Vec<u8>, Fault> {
    let path = std::env::var_os("PLAYDQMJ1_ROM_EUR")
        .map(std::path::PathBuf::from)
        .ok_or("PLAYDQMJ1_ROM_EUR must hold the path of a EUR ROM")?;
    std::fs::read(&path).map_err(|err| format!("{}: {err}", path.display()).into())
}

fn file<'a>(rom: &Rom<'a>, name: &str) -> Result<&'a [u8], Fault> {
    Ok(rom.nitrofs().file_by_path(name).ok_or(name)??)
}

fn parse_cast<'a>(rom: &Rom<'a>) -> Result<BattleCast<'a>, Fault> {
    Ok(BattleCast {
        species: MonsterSpeciesTable::parse(file(rom, "EnmyKindTbl.bin")?)?,
        enemies: BattleEnemyTable::parse(file(rom, "BtlEnmyPrm.bin")?)?,
        field_masters: FieldMasterTable::parse(file(rom, "FldMstrPrm.bin")?)?,
        battle_masters: BattleMasterTable::parse(file(rom, "BtlMstrPrm.bin")?)?,
        patterns: MasterPatternTable::parse(file(rom, "MstrPtnTbl.bin")?)?,
    })
}

fn draw_teams(
    cast: &BattleCast<'_>,
    master: u8,
    digest: &mut Digest,
) -> Result<Vec<DrawnTeam>, Fault> {
    let mut seen = Vec::new();
    for turn in 0..200u32 {
        let value = turn
            .wrapping_mul(0x0123_4567)
            .wrapping_add(u32::from(master) * 77);
        let mut prng = PrngState::new(turn * 31 + u32::from(master), value);
        let team = cast.draw_team(master, || prng.next_u32())?;
        if team.sheets().is_empty() {
            return Ok(seen);
        }
        let mut places = [0; 3];
        places[..team.sheets().len()].copy_from_slice(team.sheets());
        digest.write(&[master, u8::try_from(team.sheets().len())?]);
        digest.write_halves(&places);
        digest.write_generator(prng);
        if !seen.contains(&team) {
            seen.push(team);
        }
    }
    Ok(seen)
}

fn write_line_up(
    line: &LineUp<'_>,
    names: &MessageTable<'_>,
    digest: &mut Digest,
) -> Result<(), Fault> {
    for fighter in line.opponents() {
        let (enemy, species) = (fighter.enemy, fighter.species);
        let [vitality, mana, attributes @ ..] = enemy.stats();
        let [first, second] = enemy.drops();
        digest.write_halves(&[enemy.species_id()]);
        digest.write(&[
            enemy.level(),
            species.rank(),
            species.family(),
            fighter.gender as u8,
        ]);
        digest.write_halves(&[fighter.hp, vitality, mana, mana]);
        digest.write_halves(&attributes);
        digest.write(&enemy.actions());
        digest.write(&[enemy.instinct(), enemy.action_pattern()]);
        digest.write(&enemy.experience().to_le_bytes());
        digest.write(&enemy.gold().to_le_bytes());
        digest.write(&[first.item, second.item, first.rate, second.rate]);
        digest.write(&enemy.skill_groups());
        digest.write_halves(&enemy.stat_offsets().map(i16::cast_unsigned));
        digest.write(&[fighter.mark, enemy.flags()]);
        let mut traits = [0; 5];
        traits[..species.innate_traits().len()].copy_from_slice(species.innate_traits());
        digest.write(&traits);
        digest.write(&species.resistances());
        digest.write_halves(&[enemy.scout_hp()]);
        let name = match fighter.name {
            Some(rank) => names.raw(usize::from(rank)).ok_or("name")?,
            None => &[],
        };
        digest.write(&[fighter.scout_rate, u8::try_from(name.len())?]);
        digest.write(name);
        assert_eq!(fighter.ailment, None);
        digest.write(&[0; 3]);
    }
    if let Some(master) = line.master {
        let habits = (master.scout_habit(), master.item_rule());
        digest.write(&[habits.0.unwrap_or(0xFF), habits.1.unwrap_or(0xFF)]);
        digest.write(master.raw());
    }
    Ok(())
}

#[test]
#[ignore = "requires a EUR ROM in PLAYDQMJ1_ROM_EUR"]
fn every_master_brings_the_monsters_of_the_original_game() -> Result<(), Fault> {
    let bytes = read_eur_rom()?;
    let rom = Rom::parse(&bytes)?;
    let cast = parse_cast(&rom)?;
    let names = MessageTable::parse(file(&rom, "mes_random_monster_name.binE")?)?;
    let mut draws = Digest::new();
    let mut masters = Vec::new();
    for master in 0..=u8::MAX {
        let teams = draw_teams(&cast, master, &mut draws)?;
        if !teams.is_empty() {
            masters.push((master, teams));
        }
    }
    assert_eq!((masters.len() * 200, draws.0), DRAWS_OF_THE_GAME);

    let mut digest = Digest::new();
    let (mut battles, mut monsters) = (0, 0);
    for kind in KINDS {
        for (master, teams) in &masters {
            for (turn, team) in (0..3).zip(teams.iter().cycle()) {
                let mut prng = PrngState::new(u32::from(*master), turn * 99_991 + kind as u32);
                let line = cast.line_up(kind, *master, team, None, || prng.next_u32())?;
                battles += 1;
                monsters += line.opponents().count();
                digest.write(&[kind as u8, *master, u8::try_from(line.opponents().count())?]);
                write_line_up(&line, &names, &mut digest)?;
                digest.write_generator(prng);
            }
        }
    }
    assert_eq!((battles, monsters, digest.0), BATTLES_OF_THE_GAME);
    Ok(())
}

fn ailment_turns(rows: &[u8], ailment: Option<OpeningAilment>) -> [u8; 2] {
    let (kind, row, roll) = match ailment {
        None => return [0; 2],
        Some(OpeningAilment::Sleep { roll }) => (1, 2, roll),
        Some(OpeningAilment::Paralysis { roll }) => (2, 3, roll),
        Some(OpeningAilment::Confusion { roll }) => (3, 1, roll),
    };
    let limits = &rows[row * 4..row * 4 + 4];
    let turns = 1 + limits.iter().take_while(|&&limit| roll >= limit).count();
    [kind, u8::try_from(turns).unwrap_or(u8::MAX)]
}

#[test]
#[ignore = "requires a EUR ROM in PLAYDQMJ1_ROM_EUR"]
fn every_sheet_opens_a_battle_like_the_original_game() -> Result<(), Fault> {
    let bytes = read_eur_rom()?;
    let rom = Rom::parse(&bytes)?;
    let cast = parse_cast(&rom)?;
    let overlay = rom.arm9_overlays().get(1).ok_or("overlay 1")?;
    let start = usize::try_from(AILMENT_TURNS - overlay.ram_address)?;
    let rows = rom.overlay_bytes(overlay)?;
    let rows = rows.get(start..start + 16).ok_or("ailment turns")?;
    let mut digest = Digest::new();
    let mut loads = 0;
    let sheets = u16::try_from(cast.enemies.len())?;
    let kinds = [BattleKind::Encounter, BattleKind::RovingMaster];
    let loads_of = kinds.map(|kind| (0..sheets).map(move |sheet| (kind, sheet)));
    for (kind, sheet) in loads_of.into_iter().flatten() {
        let enemy = cast.enemies.get(usize::from(sheet)).ok_or("sheet")?;
        if enemy.species_id() == 0 {
            continue;
        }
        for turn in 0..16u32 {
            let value = turn.wrapping_mul(0x9E37_79B1).wrapping_add(sheet.into());
            let mut prng = PrngState::new(sheet.into(), value);
            let team = DrawnTeam::new(&[sheet])?;
            let line = cast.line_up(kind, 1, &team, None, || prng.next_u32())?;
            let fighter = line.opponents().next().ok_or("opponent")?;
            digest.write(&[kind as u8]);
            digest.write_halves(&[sheet, fighter.hp]);
            digest.write(&[fighter.gender as u8, fighter.scout_rate, fighter.mark]);
            digest.write(&ailment_turns(rows, fighter.ailment));
            digest.write_generator(prng);
            loads += 1;
        }
    }
    assert_eq!((loads, digest.0), LOADS_OF_THE_GAME);
    Ok(())
}

#[test]
#[ignore = "requires a EUR ROM in PLAYDQMJ1_ROM_EUR"]
fn a_forced_gender_follows_the_original_game() -> Result<(), Fault> {
    let bytes = read_eur_rom()?;
    let rom = Rom::parse(&bytes)?;
    let cast = parse_cast(&rom)?;
    let mut kinds = KINDS;
    kinds.sort_unstable_by_key(|kind| *kind as u8);
    for (forced, expected) in GENDERS_OF_THE_GAME {
        let mut digest = Digest::new();
        for kind in kinds {
            for (sheet, enemy) in (0u16..).zip(cast.enemies.iter()) {
                if enemy.species_id() == 0 {
                    continue;
                }
                let value = u32::from(sheet).wrapping_mul(0x9E37_79B1);
                let mut prng = PrngState::new(sheet.into(), value.wrapping_add(kind as u32));
                let team = DrawnTeam::new(&[sheet])?;
                let line = cast.line_up(kind, 1, &team, forced, || prng.next_u32())?;
                let fighter = line.opponents().next().ok_or("opponent")?;
                digest.write(&[kind as u8]);
                digest.write_halves(&[sheet]);
                digest.write(&[fighter.gender as u8]);
                digest.write_generator(prng);
            }
        }
        assert_eq!(digest.0, expected, "{forced:?}");
    }
    Ok(())
}
