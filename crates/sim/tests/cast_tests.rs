use playdqmj1_formats::FormatError;
use playdqmj1_formats::tables::master::{
    BTL_MSTR_MAGIC, BattleMasterTable, FLD_MSTR_MAGIC, FieldMasterTable,
};
use playdqmj1_formats::tables::monster::{
    BTL_ENMY_MAGIC, BattleEnemyTable, ENMY_KIND_MAGIC, MonsterSpeciesTable,
};
use playdqmj1_formats::tables::pattern::{MSTR_PTN_MAGIC, MasterPatternTable};
use playdqmj1_sim::cast::{
    BattleCast, BattleKind, CastError, DrawnTeam, Gender, LINKED_BATTLE_MUSIC, OpeningAilment,
};

type Fault = Box<dyn std::error::Error>;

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
        DrawnTeam::draw(&pattern, || {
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
fn a_team_holds_three_monsters_at_most() {
    let team = DrawnTeam::new(&[7, 8, 9]);
    assert_eq!(team.map(|team| team.sheets().to_vec()), Ok(vec![7, 8, 9]));
    assert_eq!(
        DrawnTeam::new(&[1; 4]),
        Err(CastError::TooManyMonsters { count: 4 })
    );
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
fn the_chief_of_three_stands_in_the_middle_and_each_monster_draws_in_turn() -> Result<(), Fault> {
    let files = Files::new();
    let cast = files.cast()?;
    let team = cast.draw_team(0, script(&[]))?;
    assert_eq!(team.sheets(), [1, 2, 3]);
    let random = script(&[8, 3, 5, 2, 16, 0, 1, 7, 0, 3]);
    let line = cast.line_up(BattleKind::RovingMaster, 0, &team, None, random)?;
    assert_eq!(line.master, cast.battle_masters.get(0));
    let seen = line
        .opponents()
        .map(|o| (o.sheet, o.gender, o.ailment, o.name, o.mark));
    let asleep = Some(OpeningAilment::Sleep { roll: 5 });
    assert_eq!(
        seen.collect::<Vec<_>>(),
        [
            (2, Gender::Negative, asleep, Some(6), 21),
            (1, Gender::Neutral, None, Some(1), 0),
            (3, Gender::Positive, None, Some(11), 23),
        ]
    );
    let rates = line.opponents().map(|o| (o.hp, o.scout_rate));
    assert_eq!(rates.collect::<Vec<_>>(), [(200, 50); 3]);
    Ok(())
}

const KINDS: [BattleKind; 6] = [
    BattleKind::Encounter,
    BattleKind::RovingMaster,
    BattleKind::Arena,
    BattleKind::MasterChallenge,
    BattleKind::Boss,
    BattleKind::MasterEvent,
];

#[test]
fn each_kind_of_battle_has_its_music() -> Result<(), Fault> {
    let usual = [40, 56, 40, 56, 41, 56];
    let last = [40, 56, 40, 56, 46, 56];
    for (sheets, expected) in [
        ([0, 2, 778], usual),
        ([780, 257, 41], usual),
        ([1, 5, 6], last),
        ([5, 1, 6], last),
        ([5, 6, 779], last),
    ] {
        let team = DrawnTeam::new(&sheets)?;
        assert_eq!(KINDS.map(|kind| kind.music(&team)), expected, "{sheets:?}");
    }
    assert_eq!(LINKED_BATTLE_MUSIC, 56);
    Ok(())
}

fn check_forced_gender(forced: Gender) -> Result<(), Fault> {
    let files = Files::new();
    let cast = files.cast()?;
    let team = DrawnTeam::new(&[1])?;
    for kind in KINDS {
        for (roll, drawn) in [
            (7, Gender::Positive),
            (8, Gender::Negative),
            (15, Gender::Negative),
            (16, Gender::Neutral),
            (17, Gender::Positive),
        ] {
            let draw = |gender| {
                let mut draws = 0;
                let line = cast.line_up(kind, 0, &team, gender, || {
                    draws += 1;
                    if draws == 1 { roll } else { 0 }
                })?;
                let gender = line.opponents().next().map(|o| o.gender);
                Ok::<_, Fault>((gender, draws))
            };
            let (free, draws) = draw(None)?;
            assert_eq!(free, Some(drawn), "{kind:?} {roll}");
            let obeyed = matches!(kind, BattleKind::Encounter | BattleKind::RovingMaster);
            let expected = if obeyed { forced } else { drawn };
            assert_eq!(draw(Some(forced))?, (Some(expected), draws), "{kind:?}");
        }
    }
    Ok(())
}

#[test]
fn a_positive_gender_is_forced_on_wild_and_roving_monsters_only() -> Result<(), Fault> {
    check_forced_gender(Gender::Positive)
}

#[test]
fn a_negative_gender_is_forced_on_wild_and_roving_monsters_only() -> Result<(), Fault> {
    check_forced_gender(Gender::Negative)
}

#[test]
fn a_neutral_gender_is_forced_on_wild_and_roving_monsters_only() -> Result<(), Fault> {
    check_forced_gender(Gender::Neutral)
}

#[test]
fn only_an_encounter_opens_with_missing_vitality() -> Result<(), Fault> {
    let files = Files::new();
    let cast = files.cast()?;
    let team = DrawnTeam::new(&[1, 3])?;
    let random = script(&[0, 0, 0, 0, 20, 0]);
    let line = cast.line_up(BattleKind::Encounter, 0, &team, None, random)?;
    assert_eq!(line.master, None);
    let seen = line
        .opponents()
        .map(|o| (o.sheet, o.hp, o.name, o.mark, o.scout_rate));
    assert_eq!(
        seen.collect::<Vec<_>>(),
        [(1, 160, None, 0, 70), (3, 200, None, 9, 70)]
    );
    let metal = DrawnTeam::new(&[5])?;
    let rate = |kind| {
        let line = cast.line_up(kind, 0, &metal, None, script(&[0; 3]))?;
        Ok::<_, Fault>(line.opponents().next().map(|o| o.scout_rate))
    };
    assert_eq!(rate(BattleKind::RovingMaster)?, Some(0));
    assert_eq!(rate(BattleKind::MasterChallenge)?, Some(70));
    Ok(())
}

#[test]
fn a_monster_opens_with_one_point_of_vitality_at_least() -> Result<(), Fault> {
    let mut files = Files::new();
    files.enemies[8 + 88 + 0x34] = 0;
    let team = DrawnTeam::new(&[1])?;
    for kind in KINDS {
        let line = files
            .cast()?
            .line_up(kind, 0, &team, None, script(&[0; 4]))?;
        assert_eq!(line.opponents().next().map(|o| o.hp), Some(1), "{kind:?}");
    }
    Ok(())
}

#[test]
fn an_ailment_strikes_below_its_odds() -> Result<(), Fault> {
    let mut files = Files::new();
    let struck = |files: &Files, value| {
        let team = DrawnTeam::new(&[1])?;
        let line =
            files
                .cast()?
                .line_up(BattleKind::Boss, 0, &team, None, script(&[0, value, 6]))?;
        Ok::<_, Fault>(line.opponents().next().and_then(|o| o.ailment))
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
fn ten_species_are_never_scouted_from_a_roving_master() -> Result<(), Fault> {
    let mut files = Files::new();
    files.species = table(ENMY_KIND_MAGIC, &vec![[0; 136]; 352]);
    let team = DrawnTeam::new(&[1])?;
    let mut refused = Vec::new();
    for species in 1u16..352 {
        files.enemies[8 + 88..][..2].copy_from_slice(&species.to_le_bytes());
        let cast = files.cast()?;
        let line = cast.line_up(BattleKind::RovingMaster, 0, &team, None, script(&[0; 3]))?;
        match line.opponents().next().map(|o| o.scout_rate) {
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
fn a_missing_record_is_named() -> Result<(), Fault> {
    let files = Files::new();
    let cast = files.cast()?;
    let absent = |table, number| Some(CastError::UnknownRecord { table, number });
    let team = |master| cast.draw_team(master, script(&[])).err();
    assert_eq!(team(2), absent("FldMstrPrm", 2));
    assert_eq!(team(1), absent("MstrPtnTbl", 0));
    let line = |kind, master, sheet| {
        let team = DrawnTeam::new(&[sheet])?;
        Ok::<_, Fault>(cast.line_up(kind, master, &team, None, script(&[])).err())
    };
    assert_eq!(line(BattleKind::Boss, 0, 6)?, absent("BtlEnmyPrm", 6));
    assert_eq!(line(BattleKind::Boss, 9, 0)?, absent("EnmyKindTbl", 0));
    assert_eq!(
        line(BattleKind::MasterEvent, 9, 1)?,
        absent("BtlMstrPrm", 9)
    );
    assert_eq!(
        line(BattleKind::Boss, 0, 4)?,
        Some(CastError::UnknownAilmentOdds { sheet: 4, rank: 4 })
    );
    Ok(())
}
