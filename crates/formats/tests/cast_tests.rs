use playdqmj1_formats::FormatError;
use playdqmj1_formats::cast::{BattleCast, BattleKind, OpeningAilment};
use playdqmj1_formats::tables::master::{
    BTL_MSTR_MAGIC, BattleMasterTable, FLD_MSTR_MAGIC, FieldMasterTable, MASTER_ITEM_RULES_LEN,
    MasterItemRules,
};
use playdqmj1_formats::tables::monster::{
    BTL_ENMY_MAGIC, BattleEnemyTable, ENMY_KIND_MAGIC, MonsterSpeciesTable,
};
use playdqmj1_formats::tables::pattern::{
    Candidate, DrawnTeam, MSTR_PTN_MAGIC, MasterPatternTable,
};

const DRAWN: u8 = 0xFF;

fn table<const N: usize>(magic: [u8; 4], rows: &[[u8; N]]) -> Vec<u8> {
    let mut bytes = magic.to_vec();
    bytes.extend_from_slice(&u32::try_from(rows.len()).unwrap_or(u32::MAX).to_le_bytes());
    bytes.extend_from_slice(rows.as_flattened());
    bytes
}

fn pattern(size: u8, imposed: [u8; 3], weights: [u8; 5], repeats: [u8; 5]) -> [u8; 26] {
    let mut row = [0; 26];
    row[0] = size;
    row[1..4].copy_from_slice(&imposed);
    row[4..9].copy_from_slice(&weights);
    row[9..14].copy_from_slice(&repeats);
    row[14..24].copy_from_slice(&[10, 1, 11, 1, 12, 1, 13, 1, 14, 1]);
    row[24..].copy_from_slice(&[0x34, 0x12]);
    row
}

fn draw(row: [u8; 26], values: &[u32]) -> Result<(Vec<u16>, usize), FormatError> {
    let bytes = table(MSTR_PTN_MAGIC, &[row]);
    let table = MasterPatternTable::parse(&bytes)?;
    let mut used = 0;
    let team = table.get(0).map(|pattern| {
        pattern.draw(|| {
            used += 1;
            values.get(used - 1).copied().unwrap_or(u32::MAX)
        })
    });
    let sheets = team.map(|team| team.sheets().to_vec());
    Ok((sheets.unwrap_or_default(), used))
}

#[test]
fn a_place_is_imposed_or_drawn_by_weight() -> Result<(), FormatError> {
    let weights = [0, 45, 45, 5, 5];
    let once = [0; 5];
    let drawn = [0, DRAWN, DRAWN];
    let sheet = |rank: u16| 0x10A + rank;
    let team = |ranks: [u16; 3]| ranks.map(sheet).to_vec();
    for (values, ranks) in [
        ([0, 0], [0, 1, 2]),
        ([44, 44], [0, 1, 2]),
        ([45, 44], [0, 2, 1]),
        ([89, 45], [0, 2, 3]),
        ([99, 94], [0, 4, 3]),
        ([100, 104], [0, 1, 3]),
    ] {
        let given = pattern(3, drawn, weights, once);
        let expected = (team(ranks), 2);
        assert_eq!(draw(given, &values)?, expected, "{values:?}");
    }
    let repeats = pattern(3, drawn, weights, [0, 1, 0, 0, 0]);
    assert_eq!(draw(repeats, &[0, 44])?, (team([0, 1, 1]), 2));
    let imposed = pattern(2, [4, 4, 4], weights, once);
    assert_eq!(draw(imposed, &[])?, (vec![sheet(4); 2], 0));
    let empty = pattern(0, [DRAWN; 3], weights, once);
    assert_eq!(draw(empty, &[])?, (Vec::new(), 0));
    let exhausted = pattern(3, [DRAWN; 3], [9, 0, 0, 0, 0], once);
    assert_eq!(draw(exhausted, &[8])?, (vec![sheet(0), 0, 0], 1));
    Ok(())
}

#[test]
fn a_pattern_outside_its_own_table_is_refused() -> Result<(), FormatError> {
    let good = pattern(3, [0, DRAWN, 0x80], [1, 2, 3, 4, 5], [0, 1, 0, 1, 0]);
    let bytes = table(MSTR_PTN_MAGIC, &[good, good]);
    let table_of = MasterPatternTable::parse(&bytes)?;
    assert_eq!((table_of.len(), table_of.is_empty()), (2, false));
    let first = table_of.find(0x1234);
    assert_eq!(first.map(|p| (p.id(), p.size())), Some((0x1234, 3)));
    assert_eq!(first.map(|p| p.raw()), Some(&good[..]));
    assert_eq!(table_of.find(0x1235), None);
    let imposed = first.map(|p| [0, 1, 2, 3].map(|place| p.imposed(place)));
    assert_eq!(imposed, Some([Some(0), None, None, None]));
    let last = Candidate {
        sheet: 0x10E,
        weight: 5,
        repeats: false,
    };
    assert_eq!(first.and_then(|p| p.candidate(4)), Some(last));
    assert_eq!(first.and_then(|p| p.candidate(5)), None);

    let refused = |row| {
        let bytes = table(MSTR_PTN_MAGIC, &[good, row]);
        MasterPatternTable::parse(&bytes).err()
    };
    let fault = |field, value, max| FormatError::InvalidField {
        table: "MstrPtnTbl",
        record: 1,
        field,
        value,
        max,
    };
    let large = pattern(4, [0; 3], [1; 5], [0; 5]);
    assert_eq!(refused(large), Some(fault("size", 4, 3)));
    let beyond = pattern(3, [0, 0, 5], [1; 5], [0; 5]);
    assert_eq!(refused(beyond), Some(fault("imposed rank", 5, 4)));
    assert!(matches!(
        DrawnTeam::new(&[1; 4]),
        Err(FormatError::TooManyRecords {
            count: 4,
            max: 3,
            ..
        })
    ));
    Ok(())
}

#[test]
fn master_fields_come_from_their_offsets() -> Result<(), FormatError> {
    let mut row: [u8; 20] = std::array::from_fn(|at| u8::try_from(at).unwrap_or(0));
    let set = table(BTL_MSTR_MAGIC, &[row]);
    let master = BattleMasterTable::parse(&set)?.get(0);
    assert_eq!(master.map(|m| m.model()), Some(0));
    assert_eq!(master.and_then(|m| m.scout_habit()), Some(4));
    assert_eq!(master.and_then(|m| m.item_rule()), Some(5));
    assert_eq!(
        master.map(|m| (m.drop_rate(), m.drop_item())),
        Some((9, 10))
    );
    assert_eq!(master.map(|m| m.gold()), Some(0x0F0E_0D0C));
    assert_eq!(master.map(|m| m.monster_marks()), Some([16, 17, 18]));
    row[4..6].fill(0xFF);
    let unset = table(BTL_MSTR_MAGIC, &[row]);
    let master = BattleMasterTable::parse(&unset)?.get(0);
    assert_eq!(
        master.map(|m| (m.scout_habit(), m.item_rule())),
        Some((None, None))
    );

    let field = table(FLD_MSTR_MAGIC, &[[7, 8, 9, 10]]);
    let master = FieldMasterTable::parse(&field)?.get(0);
    let read = master.map(|m| (m.model(), m.speech_family(), m.pattern_id()));
    assert_eq!(read, Some((7, 8, 0x0A09)));

    let rules: [u8; MASTER_ITEM_RULES_LEN] =
        std::array::from_fn(|at| u8::try_from(at).unwrap_or(0));
    let rules = MasterItemRules::parse(&rules)?;
    assert_eq!(rules.items(0), Some([0, 1]));
    assert_eq!(rules.items(13), Some([26, 27]));
    assert_eq!(rules.items(14), None);
    assert!(matches!(
        MasterItemRules::parse(&[0; 27]),
        Err(FormatError::InvalidLength { actual: 27, .. })
    ));
    Ok(())
}

struct Files {
    species: Vec<u8>,
    enemies: Vec<u8>,
    field: Vec<u8>,
    battle: Vec<u8>,
    patterns: Vec<u8>,
}

impl Files {
    fn new() -> Self {
        let enemies: [[u8; 88]; 6] = std::array::from_fn(|number| {
            let mut row = [0; 88];
            row[0] = u8::try_from(number).unwrap_or(0);
            row[0x33] = 70;
            row[0x34] = 200;
            row
        });
        let mut enemies = enemies;
        enemies[2][0x31..0x33].copy_from_slice(&[1, 3]);
        enemies[3][0x50] = 9;
        enemies[4][0x32] = 4;
        enemies[5][0] = 174;
        let mut master = [0; 20];
        master[16..19].copy_from_slice(&[21, 0, 23]);
        let mut row = pattern(3, [0, 1, 2], [0; 5], [0; 5]);
        row[14..20].copy_from_slice(&[1, 0, 2, 0, 3, 0]);
        Self {
            species: table(ENMY_KIND_MAGIC, &vec![[0; 136]; 175]),
            enemies: table(BTL_ENMY_MAGIC, &enemies),
            field: table(FLD_MSTR_MAGIC, &[[0, 0, 0x34, 0x12], [0; 4]]),
            battle: table(BTL_MSTR_MAGIC, &[master]),
            patterns: table(MSTR_PTN_MAGIC, &[row]),
        }
    }

    fn cast(&self) -> Result<BattleCast<'_>, FormatError> {
        Ok(BattleCast {
            species: MonsterSpeciesTable::parse(&self.species)?,
            enemies: BattleEnemyTable::parse(&self.enemies)?,
            field_masters: FieldMasterTable::parse(&self.field)?,
            battle_masters: BattleMasterTable::parse(&self.battle)?,
            patterns: MasterPatternTable::parse(&self.patterns)?,
        })
    }
}

fn script(values: &[u32]) -> impl FnMut() -> u32 {
    let mut values = values.iter();
    move || values.next().copied().unwrap_or(u32::MAX)
}

#[test]
fn the_chief_of_three_stands_in_the_middle_and_each_monster_draws_in_turn()
-> Result<(), FormatError> {
    let files = Files::new();
    let cast = files.cast()?;
    let team = cast.draw_team(0, script(&[]))?;
    assert_eq!(team.sheets(), [1, 2, 3]);
    let random = script(&[8, 3, 5, 2, 16, 0, 1, 7, 0, 3]);
    let line = cast.line_up(BattleKind::RovingMaster, 0, &team, random)?;
    assert_eq!(line.master, cast.battle_masters.get(0));
    let seen = line
        .opponents
        .iter()
        .map(|o| (o.sheet, o.gender, o.ailment, o.name, o.mark));
    let asleep = Some(OpeningAilment::Sleep { roll: 5 });
    assert_eq!(
        seen.collect::<Vec<_>>(),
        [
            (2, 1, asleep, Some(6), 21),
            (1, 2, None, Some(1), 0),
            (3, 0, None, Some(11), 23),
        ]
    );
    let rates = line.opponents.iter().map(|o| (o.hp, o.scout_rate));
    assert_eq!(rates.collect::<Vec<_>>(), [(200, 50); 3]);
    Ok(())
}

#[test]
fn only_an_encounter_opens_with_missing_vitality() -> Result<(), FormatError> {
    let files = Files::new();
    let cast = files.cast()?;
    let team = DrawnTeam::new(&[1, 3])?;
    let random = script(&[0, 0, 0, 0, 20, 0]);
    let line = cast.line_up(BattleKind::Encounter, 0, &team, random)?;
    assert_eq!(line.master, None);
    let seen = line
        .opponents
        .iter()
        .map(|o| (o.sheet, o.hp, o.name, o.mark, o.scout_rate));
    assert_eq!(
        seen.collect::<Vec<_>>(),
        [(1, 160, None, 0, 70), (3, 200, None, 9, 70)]
    );
    let metal = DrawnTeam::new(&[5])?;
    let rate = |kind| {
        let line = cast.line_up(kind, 0, &metal, script(&[0; 3]))?;
        Ok::<_, FormatError>(line.opponents.first().map(|o| o.scout_rate))
    };
    assert_eq!(rate(BattleKind::RovingMaster)?, Some(0));
    assert_eq!(rate(BattleKind::MasterChallenge)?, Some(70));
    Ok(())
}

#[test]
fn an_ailment_strikes_below_its_odds() -> Result<(), FormatError> {
    let mut files = Files::new();
    let struck = |files: &Files, value| {
        let team = DrawnTeam::new(&[1])?;
        let line = files
            .cast()?
            .line_up(BattleKind::Boss, 0, &team, script(&[0, value, 6]))?;
        Ok::<_, FormatError>(line.opponents.first().and_then(|o| o.ailment))
    };
    let kinds = [
        OpeningAilment::Sleep { roll: 6 },
        OpeningAilment::Paralysis { roll: 6 },
        OpeningAilment::Confusion { roll: 6 },
    ];
    for (code, ailment) in (1u8..).zip(kinds) {
        for (rank, odds) in [(0u8, 0u32), (1, 1), (2, 2), (3, 4)] {
            files.enemies[8 + 88 + 0x31..][..2].copy_from_slice(&[code, rank]);
            for value in 0..4 {
                let expected = (value < odds).then_some(ailment);
                assert_eq!(struck(&files, value)?, expected, "{rank} {value}");
            }
        }
    }
    Ok(())
}

#[test]
fn ten_species_are_never_scouted_from_a_roving_master() -> Result<(), FormatError> {
    let mut files = Files::new();
    files.species = table(ENMY_KIND_MAGIC, &vec![[0; 136]; 352]);
    let team = DrawnTeam::new(&[1])?;
    let mut refused = Vec::new();
    for species in 1u16..352 {
        files.enemies[8 + 88..][..2].copy_from_slice(&species.to_le_bytes());
        let cast = files.cast()?;
        let line = cast.line_up(BattleKind::RovingMaster, 0, &team, script(&[0; 3]))?;
        match line.opponents.first().map(|o| o.scout_rate) {
            Some(50) => {}
            rate => refused.push((species, rate)),
        }
    }
    let expected = [174].into_iter().chain(336..=344);
    assert_eq!(
        refused,
        expected.map(|id| (id, Some(0))).collect::<Vec<_>>()
    );
    Ok(())
}

#[test]
fn a_missing_record_is_named() -> Result<(), FormatError> {
    let files = Files::new();
    let cast = files.cast()?;
    let absent = |table, kind| Some(FormatError::UnknownRecord { table, kind });
    let team = |master| cast.draw_team(master, script(&[])).err();
    assert_eq!(team(2), absent("FldMstrPrm", 2));
    assert_eq!(team(1), absent("MstrPtnTbl", 0));
    let line = |kind, master, sheet| {
        let team = DrawnTeam::new(&[sheet])?;
        Ok::<_, FormatError>(cast.line_up(kind, master, &team, script(&[])).err())
    };
    assert_eq!(line(BattleKind::Boss, 0, 6)?, absent("BtlEnmyPrm", 6));
    assert_eq!(line(BattleKind::Boss, 9, 0)?, absent("EnmyKindTbl", 0));
    assert_eq!(
        line(BattleKind::MasterEvent, 9, 1)?,
        absent("BtlMstrPrm", 9)
    );
    assert_eq!(
        line(BattleKind::Boss, 0, 4)?,
        Some(FormatError::InvalidField {
            table: "BtlEnmyPrm",
            record: 4,
            field: "ailment odds",
            value: 4,
            max: 3,
        })
    );
    Ok(())
}
