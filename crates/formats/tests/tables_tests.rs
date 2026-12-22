mod rom;

use playdqmj1_formats::tables::ai::{
    AI_ACTION_LEN, AI_CORRECT_LEN, AI_INTEL_LEN, AI_PATTERN_BLOCK_BYTES, AI_PATTERN_RULES,
    AI_TARGET_ALLY_LEN, AI_TARGET_ENEMY_LEN, AI_TARGET_ITEM_LEN, AiTables,
};
use playdqmj1_formats::tables::encounter::EncounterTable;
use playdqmj1_formats::tables::growth::{
    ABILITY_TABLE_LEN, AbilityCurveTable, DAMAGE_RECORD_SIZE, DamageItemTable, DamageTable,
    ExperienceTable, LEVELS_COUNT,
};
use playdqmj1_formats::tables::item::{ITEM_MAGIC, ItemTable};
use playdqmj1_formats::tables::monster::{
    BTL_ENMY_MAGIC, BattleEnemyTable, BattleMasterTable, ENMY_KIND_MAGIC, FieldEnemyTable,
    FieldMasterTable, MonsterSpeciesTable,
};
use playdqmj1_formats::tables::skill::{
    SKILL_BONUS_LEN, SKILL_MAGIC, SkillBonusTable, SkillPointTable, SkillSetTable, SkillTier,
    TOKUGI_RECORD_SIZE, TokugiTable,
};
use playdqmj1_formats::tables::synthesis::{ChgContentTable, ChgMnstrTable, OmiaiTable};
use playdqmj1_formats::{
    FormatError, MessageTable, decode_char, decode_string, encode_char, encode_string,
};
use playdqmj1_nds::Rom;

#[test]
fn round_trips_multi5_dqmj1_text() {
    let sample = "Banque Dépôt! 123-abc";
    let encoded = encode_string(sample);
    assert!(encoded.is_some());
    if let Some(bytes) = encoded {
        assert_eq!(decode_string(&bytes), sample);
    }

    let table_bytes = [
        0x11, 0x33, 0x30, 0x28, 0xFF, 0x0C, 0x25, 0x32, 0x35, 0x39, 0x29, 0xFF,
    ];
    let parsed = MessageTable::parse(&table_bytes);
    assert!(parsed.is_ok());
    if let Ok(tbl) = parsed {
        assert_eq!(tbl.len(), 2);
        assert_eq!(tbl.decode(0).as_deref(), Some("Gold"));
        assert_eq!(tbl.decode(1).as_deref(), Some("Banque"));
    }
}

#[test]
fn glyph_codes_map_both_ways_and_unmapped_codes_stay_visible() {
    let mapped: Vec<u8> = (0..=u8::MAX)
        .filter(|&byte| decode_char(byte).is_some())
        .collect();
    let expected: Vec<u8> = (0x00..=0x6B)
        .chain([0x9B, 0xAC, 0xCC, 0xCD, 0xFE])
        .collect();
    assert_eq!(mapped, expected);
    for byte in mapped {
        assert_eq!(decode_char(byte).and_then(encode_char), Some(byte));
    }
    assert_eq!(
        decode_string(&[0x0A, 0x3E, 0x3F, 0x55, 0x6B, 0x9B, 0xAC, 0xCC, 0xCD, 0xFE]),
        " zÀßü'.-!\n"
    );
    assert_eq!(decode_string(&[0x6C, 0xC9, 0xF5, 0xFF]), "{6c}{c9}{f5}");
    assert_eq!(encode_char('{'), None);
}

fn one_row_table(magic: [u8; 4], row: &[u8]) -> Vec<u8> {
    let mut bytes = magic.to_vec();
    bytes.extend_from_slice(&1u32.to_le_bytes());
    bytes.extend_from_slice(row);
    bytes
}

#[test]
fn species_resistances_hold_one_nibble_per_element() -> Result<(), FormatError> {
    let mut row = [0u8; 136];
    row[0x44] = 0x51;
    row[0x45] = 0x07;
    row[0x52] = 0x60;
    row[0x53] = 0x77;
    let bytes = one_row_table(ENMY_KIND_MAGIC, &row);
    let table = MonsterSpeciesTable::parse(&bytes)?;
    let mut expected = [0u8; 31];
    expected[1] = 1;
    expected[2] = 5;
    expected[3] = 7;
    expected[30] = 6;
    let tiers = table.get(0).map(|species| species.resistances());
    assert_eq!(tiers.map(|tiers| tiers.to_vec()), Some(expected.to_vec()));
    Ok(())
}

fn numbered_row<const N: usize>() -> [u8; N] {
    let mut row = [0; N];
    for (byte, value) in row.iter_mut().zip((0..=u8::MAX).cycle()) {
        *byte = value;
    }
    row
}

const fn half(offset: u8) -> u16 {
    u16::from_le_bytes([offset, offset + 1])
}

#[test]
fn species_fields_come_from_their_offsets() -> Result<(), FormatError> {
    let mut row = numbered_row::<136>();
    row[4] = 0x72;
    row[0x0C] = 0xE7;
    row[0x0D..0x12].copy_from_slice(&[3, 22, 0, 9, 9]);
    let bytes = one_row_table(ENMY_KIND_MAGIC, &row);
    let table = MonsterSpeciesTable::parse(&bytes)?;
    for species in table.iter() {
        assert_eq!(species.library_number(), 0);
        assert_eq!(species.family(), 7);
        assert_eq!(species.weapon_types(), 0x67);
        assert_eq!(species.innate_traits(), [3, 22]);
        assert_eq!(
            species.max_stats().to_array(),
            [28, 30, 32, 34, 36, 38].map(half)
        );
        assert_eq!(species.growth_curves().len(), 6);
        assert_eq!(species.growth_curves()[0], [40, 41, 42, 43]);
        assert_eq!(species.growth_curves()[5], [60, 61, 62, 63]);
        assert_eq!(species.skill_group(), 0x40);
    }
    assert_eq!(table.iter().count(), 1);
    row[0x0D..0x12].copy_from_slice(&[1, 2, 3, 4, 5]);
    let bytes = one_row_table(ENMY_KIND_MAGIC, &row);
    let full = MonsterSpeciesTable::parse(&bytes)?.get(0);
    assert_eq!(full.map(|s| s.innate_traits()), Some(&[1, 2, 3, 4, 5][..]));
    Ok(())
}

#[test]
fn enemy_fields_come_from_their_offsets() -> Result<(), FormatError> {
    let mut row = numbered_row::<88>();
    row[0x44..0x46].copy_from_slice(&(-6_773i16).to_le_bytes());
    let bytes = one_row_table(BTL_ENMY_MAGIC, &row);
    let table = BattleEnemyTable::parse(&bytes)?;
    for enemy in table.iter() {
        assert_eq!(enemy.species_id(), half(0));
        assert_eq!(enemy.level(), 0x30);
        assert_eq!(enemy.stats(), [52, 54, 56, 58, 60, 62].map(half));
        assert_eq!(enemy.stat_offsets()[0], -6_773);
        assert_eq!(enemy.stat_offsets()[5], half(78).cast_signed());
        assert_eq!(enemy.skill_groups(), [84, 85, 86]);
        assert_eq!(enemy.raw(), row);
    }
    assert_eq!(table.iter().count(), 1);
    assert_eq!(table.get(1), None);
    Ok(())
}

#[test]
fn item_and_skill_tier_fields_come_from_their_offsets() -> Result<(), FormatError> {
    let row = numbered_row::<92>();
    let bytes = one_row_table(ITEM_MAGIC, &row);
    for item in ItemTable::parse(&bytes)?.iter() {
        assert_eq!((item.category(), item.field_effect()), (0, 3));
        assert_eq!((item.weapon_type(), item.taught_skill_group()), (8, 22));
        assert_eq!(item.weapon_bonuses(), [26, 27, 22, 23, 24, 25]);
        assert_eq!(
            (item.use_up_chance(), item.min_effect(), item.max_effect()),
            (1, 5, 6)
        );
    }
    let row = numbered_row::<240>();
    let bytes = one_row_table(SKILL_MAGIC, &row);
    for set in SkillSetTable::parse(&bytes)?.iter() {
        let last = SkillTier {
            cost: half(42),
            tokugi: half(152),
            replaced: [154, 156, 158].map(half),
            effect: 200,
        };
        assert_eq!(set.tiers().count(), 10);
        assert_eq!(set.tiers().last(), Some(last));
        assert_eq!(set.tier(0).map(|tier| tier.effect), Some(0xA4));
        assert_eq!(set.tier(10), None);
    }
    Ok(())
}

#[test]
fn battle_fields_of_a_skill_come_from_their_offsets() -> Result<(), FormatError> {
    let mut row = numbered_row::<TOKUGI_RECORD_SIZE>();
    row[2..4].copy_from_slice(&(-2i16).to_le_bytes());
    let table = TokugiTable::parse(&row)?;
    let entry = table.get(0).ok_or(FormatError::InvalidLength {
        table: "TokugiDataTbl",
        expected: 1,
        actual: 0,
    })?;
    assert_eq!((entry.signed_mp_cost(), entry.mp_cost()), (-2, 0xFFFE));
    assert_eq!((entry.target_side(), entry.target_spread()), (5, 6));
    assert_eq!(entry.ai_restrictions(), 25);
    assert_eq!(
        (entry.tension_flags(), entry.weapon_flags()),
        (half(34), half(38))
    );
    let rules = numbered_row::<{ 2 * DAMAGE_RECORD_SIZE }>();
    let damage = DamageTable::parse(&rules)?;
    assert_eq!(
        [0, 1, 2].map(|row| damage.formula_index(row)),
        [Some(0), Some(8), None]
    );
    assert_eq!(
        [0, 1, 2].map(|row| damage.reach(row)),
        [Some(4), Some(12), None]
    );
    let items = DamageItemTable::parse(&rules)?;
    assert_eq!(
        [0, 1, 2].map(|row| items.effect_flags(row)),
        [Some(4), Some(12), None]
    );
    Ok(())
}

#[test]
fn skill_bonuses_hold_one_row_for_vitality_and_one_for_attributes() -> Result<(), FormatError> {
    let data = numbered_row::<SKILL_BONUS_LEN>();
    let table = SkillBonusTable::parse(&data)?;
    let steps = |stat| [0, 9, 10].map(|step| table.amount(stat, step));
    assert_eq!(steps(0), [Some(0), Some(9), None]);
    assert_eq!(steps(1), [Some(0), Some(9), None]);
    assert_eq!(steps(2), [Some(12), Some(21), None]);
    assert_eq!(steps(5), [Some(12), Some(21), None]);
    assert_eq!(steps(6), [None; 3]);
    for wrong in [&data[..23], &[0; 25]] {
        assert!(matches!(
            SkillBonusTable::parse(wrong),
            Err(FormatError::InvalidLength { expected: 24, .. })
        ));
    }
    Ok(())
}

#[test]
fn a_growth_step_is_indexed_by_the_level_left() -> Result<(), FormatError> {
    let mut data = [0u8; ABILITY_TABLE_LEN];
    let curve = &mut data[2 * LEVELS_COUNT..3 * LEVELS_COUNT];
    curve[0] = 200;
    curve[1] = 3;
    curve[98] = 4;
    let table = AbilityCurveTable::parse(&data)?;
    assert_eq!(table.delta(2, 0), None);
    assert_eq!(table.delta(2, 1), Some(3));
    assert_eq!(table.delta(2, 98), Some(4));
    assert_eq!(table.delta(2, 99), None);
    assert_eq!(table.delta(32, 1), None);
    Ok(())
}

#[test]
fn rejects_malformed_tables_without_panicking() {
    assert!(matches!(
        MonsterSpeciesTable::parse(b"BAD!"),
        Err(FormatError::InvalidMagic { .. })
    ));
    assert!(matches!(
        SkillPointTable::parse(&[0u8; 10]),
        Err(FormatError::InvalidLength { .. })
    ));
    assert!(matches!(
        AbilityCurveTable::parse(&[0u8; 12]),
        Err(FormatError::InvalidLength { .. })
    ));
    assert!(matches!(
        ExperienceTable::parse(&[0u8; 12]),
        Err(FormatError::InvalidLength { .. })
    ));
    assert!(matches!(
        TokugiTable::parse(&[0u8; 7]),
        Err(FormatError::InvalidAlignment { .. })
    ));
    assert!(matches!(
        ItemTable::parse(b"ITEM\x01\x00\x00\x00\x00"),
        Err(FormatError::InvalidLength { .. })
    ));
}

#[test]
fn rejects_boundary_table_indices_without_overflow() -> Result<(), FormatError> {
    let ai = AiTables::parse(
        &[0u8; AI_ACTION_LEN],
        &[0u8; AI_CORRECT_LEN],
        &[0u8; AI_INTEL_LEN],
        &[0u8; AI_PATTERN_BLOCK_BYTES],
        &[0u8; AI_TARGET_ALLY_LEN],
        &[0u8; AI_TARGET_ENEMY_LEN],
        &[0u8; AI_TARGET_ITEM_LEN],
    )?;
    assert_eq!(ai.pattern_group_count(), 1);
    assert!(ai.pattern_rule(0, AI_PATTERN_RULES - 1).is_some());
    assert_eq!(ai.pattern_rule(0, AI_PATTERN_RULES), None);
    assert_eq!(ai.pattern_rule(1, 0), None);
    assert_eq!(ai.pattern_rule(u8::MAX, usize::MAX), None);

    let mut groups = [0u8; 2 * AI_PATTERN_BLOCK_BYTES];
    groups[AI_PATTERN_BLOCK_BYTES] = 7;
    let two = AiTables::parse(
        ai.action,
        ai.correct,
        ai.intel,
        &groups,
        ai.target_ally,
        ai.target_enemy,
        ai.target_item,
    )?;
    assert_eq!(
        two.pattern_rule(1, 0).map(|rule| rule.condition_id),
        Some(7)
    );
    assert_eq!(two.pattern_rule(0, AI_PATTERN_RULES), None);
    assert_eq!(
        AiTables::parse(
            ai.action,
            ai.correct,
            ai.intel,
            &[0u8; 16],
            ai.target_ally,
            ai.target_enemy,
            ai.target_item,
        ),
        Err(FormatError::InvalidAlignment {
            table: "AI_PatternTbl",
            size: 16,
            stride: AI_PATTERN_BLOCK_BYTES,
        })
    );

    let dmg = DamageTable::parse(&[0u8; DAMAGE_RECORD_SIZE])?;
    assert_eq!(dmg.entry(usize::MAX / DAMAGE_RECORD_SIZE), None);

    let ditem = DamageItemTable::parse(&[0u8; DAMAGE_RECORD_SIZE])?;
    assert_eq!(ditem.record(usize::MAX / DAMAGE_RECORD_SIZE), None);
    assert_eq!(ditem.effect_flags(usize::MAX / DAMAGE_RECORD_SIZE), None);
    Ok(())
}

#[test]
#[ignore = "requires a EUR ROM in PLAYDQMJ1_ROM_EUR"]
fn parses_all_real_eur_game_tables() -> Result<(), Box<dyn std::error::Error>> {
    let bytes = rom::read_eur()?;
    let rom = Rom::parse(&bytes)?;
    let fs = rom.nitrofs();
    let get = |name: &str| -> Result<&[u8], Box<dyn std::error::Error>> {
        let Some(res) = fs.file_by_path(name) else {
            return Err(format!("missing {name}").into());
        };
        Ok(res?)
    };

    let species = MonsterSpeciesTable::parse(get("EnmyKindTbl.bin")?)?;
    assert_eq!(species.len(), 352);
    let slime = species.get(1);
    assert!(slime.is_some());
    if let Some(s) = slime {
        let stats = s.max_stats();
        assert_eq!(stats.hp, 910);
        assert_eq!(stats.mp, 600);
        assert_eq!(stats.attack, 820);
        assert_eq!(stats.defense, 900);
        assert_eq!(stats.agility, 800);
        assert_eq!(stats.wisdom, 840);
    }

    assert_eq!(BattleEnemyTable::parse(get("BtlEnmyPrm.bin")?)?.len(), 880);
    assert_eq!(FieldEnemyTable::parse(get("FldEnmyPrm.bin")?)?.len(), 880);
    assert_eq!(BattleMasterTable::parse(get("BtlMstrPrm.bin")?)?.len(), 256);
    assert_eq!(FieldMasterTable::parse(get("FldMstrPrm.bin")?)?.len(), 256);

    let skills = SkillSetTable::parse(get("SkillTbl.bin")?)?;
    assert_eq!(skills.len(), 194);
    assert_eq!(skills.get(1).map(|s| s.max_points()), Some(50));

    let tokugi = TokugiTable::parse(get("TokugiDataTbl.bin")?)?;
    assert_eq!(tokugi.len(), 256);
    assert_eq!(tokugi.get(1).map(|t| t.mp_cost()), Some(2));
    assert_eq!(tokugi.get(2).map(|t| t.mp_cost()), Some(4));

    let sp = SkillPointTable::parse(get("SkillPointTbl.bin")?)?;
    assert_eq!(sp.points_at_level(5), Some(7));
    assert_eq!(sp.points_at_level(8), Some(11));

    assert_eq!(ItemTable::parse(get("ItemTbl.bin")?)?.len(), 174);
    assert_eq!(
        AbilityCurveTable::parse(get("AbilityTbl.bin")?)?.delta(2, 2),
        Some(1)
    );
    assert_eq!(
        ExperienceTable::parse(get("ExperienceTbl.bin")?)?.exp_for_level(1, 2),
        Some(3)
    );
    assert_eq!(DamageTable::parse(get("DamageTbl.bin")?)?.len(), 256);
    assert_eq!(
        DamageItemTable::parse(get("DamageItemTbl.bin")?)?.len(),
        160
    );

    let ai = AiTables::parse(
        get("AI_ActionTBL.bin")?,
        get("AI_CorrectTbl.bin")?,
        get("AI_IntelTBL.bin")?,
        get("AI_PatternTbl.bin")?,
        get("AI_TargetSelectAllyTbl.bin")?,
        get("AI_TargetSelectEnemyTbl.bin")?,
        get("AI_TargetSelectItemTbl.bin")?,
    )?;
    assert_eq!(ai.pattern_group_count(), 131);

    assert_eq!(ChgMnstrTable::parse(get("ChgMnstrTbl.bin")?)?.len(), 51);
    assert_eq!(
        ChgContentTable::parse(get("ChgContentTbl.bin")?)?.len(),
        200
    );
    assert_eq!(OmiaiTable::parse(get("omiaitbl.bin")?)?.len(), 61);

    let mut enct_count = 0usize;
    for entry in fs.entries() {
        if std::path::Path::new(&entry.path)
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("enct"))
        {
            let tbl = EncounterTable::parse(fs.file_by_id(usize::from(entry.file_id))?)?;
            assert!(!tbl.is_empty());
            enct_count += 1;
        }
    }
    assert_eq!(enct_count, 66);

    let bank_en = MessageTable::parse(get("mes_bank.binE")?)?;
    assert_eq!(bank_en.decode(0).as_deref(), Some("Gold Bank"));
    let bank_fr = MessageTable::parse(get("mes_bank.binF")?)?;
    assert_eq!(bank_fr.decode(0).as_deref(), Some("Banque"));
    assert_eq!(bank_fr.decode(1).as_deref(), Some("Dépôt"));
    Ok(())
}

#[test]
#[ignore = "requires a EUR ROM in PLAYDQMJ1_ROM_EUR"]
fn real_eur_team_tables_stay_within_the_documented_ranges() -> Result<(), Box<dyn std::error::Error>>
{
    let bytes = rom::read_eur()?;
    let rom = Rom::parse(&bytes)?;
    let get = |name: &str| rom.nitrofs().file_by_path(name).transpose();
    let species = MonsterSpeciesTable::parse(get("EnmyKindTbl.bin")?.ok_or("EnmyKindTbl")?)?;
    let mut numbers: Vec<u8> = Vec::new();
    for entry in species.iter().filter(|entry| entry.library_number() != 0) {
        numbers.push(entry.library_number());
        assert!((1..=8).contains(&entry.family()));
        let tiers = entry.resistances();
        assert!(tiers.iter().all(|tier| [0, 1, 5, 7].contains(tier)));
        assert_eq!(tiers[28..], [0; 3]);
    }
    numbers.sort_unstable();
    assert_eq!(numbers, (1..=210).collect::<Vec<u8>>());

    let sets = SkillSetTable::parse(get("SkillTbl.bin")?.ok_or("SkillTbl")?)?;
    assert_eq!(sets.iter().filter(|set| set.max_points() > 0).count(), 192);
    let mut tiers = sets.iter().flat_map(|set| set.tiers().collect::<Vec<_>>());
    assert!(tiers.all(|tier| tier.tokugi == 0 || tier.effect == 0));

    let items = ItemTable::parse(get("ItemTbl.bin")?.ok_or("ItemTbl")?)?;
    assert_eq!(items.iter().filter(|item| item.category() >= 2).count(), 75);

    let enemies = BattleEnemyTable::parse(get("BtlEnmyPrm.bin")?.ok_or("BtlEnmyPrm")?)?;
    let playable = |id: u16| {
        let entry = species.get(usize::from(id));
        entry.is_some_and(|entry| entry.library_number() != 0)
    };
    let recruits = enemies.iter().filter(|enemy| playable(enemy.species_id()));
    assert_eq!(recruits.count(), 818);
    Ok(())
}
