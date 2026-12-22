mod rom;

use playdqmj1_formats::tables::ai::{
    AI_ACTION_LEN, AI_CORRECT_LEN, AI_INTEL_LEN, AI_PATTERN_BLOCK_BYTES, AI_PATTERN_RULES,
    AI_TARGET_ALLY_LEN, AI_TARGET_ENEMY_LEN, AI_TARGET_ITEM_LEN, AiTables,
};
use playdqmj1_formats::tables::encounter::EncounterTable;
use playdqmj1_formats::tables::growth::{
    AbilityCurveTable, DAMAGE_RECORD_SIZE, DamageItemTable, DamageTable, ExperienceTable,
};
use playdqmj1_formats::tables::item::ItemTable;
use playdqmj1_formats::tables::monster::{
    BattleEnemyTable, BattleMasterTable, FieldEnemyTable, FieldMasterTable, MonsterSpeciesTable,
};
use playdqmj1_formats::tables::skill::{SkillPointTable, SkillSetTable, TokugiTable};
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
        AbilityCurveTable::parse(get("AbilityTbl.bin")?)?.delta(2, 3),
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
