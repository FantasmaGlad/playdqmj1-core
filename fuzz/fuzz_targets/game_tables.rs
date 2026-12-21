#![no_main]

use std::hint::black_box;

use libfuzzer_sys::fuzz_target;
use playdqmj1_core::formats::tables::ai::{
    AI_ACTION_LEN, AI_CORRECT_LEN, AI_INTEL_LEN, AI_PATTERN_BLOCK_BYTES, AI_TARGET_ALLY_LEN,
    AI_TARGET_ENEMY_LEN, AI_TARGET_ITEM_LEN, AiTables,
};
use playdqmj1_core::formats::tables::encounter::{ENCT_MAGIC, EncounterTable};
use playdqmj1_core::formats::tables::growth::{
    ABILITY_TABLE_LEN, AbilityCurveTable, DAMAGE_RECORD_SIZE, DamageItemTable, DamageTable,
    EXP_TABLE_LEN, ExperienceTable,
};
use playdqmj1_core::formats::tables::item::{ITEM_MAGIC, ItemTable};
use playdqmj1_core::formats::tables::monster::{
    BTL_ENMY_MAGIC, BTL_MSTR_MAGIC, BattleEnemyTable, BattleMasterTable, ENMY_KIND_MAGIC,
    FLD_ENMY_MAGIC, FLD_MSTR_MAGIC, FieldEnemyTable, FieldMasterTable, MonsterSpeciesTable,
};
use playdqmj1_core::formats::tables::skill::{
    SKILL_MAGIC, SKILL_POINT_LEVELS, SkillPointTable, SkillSetTable, TOKUGI_RECORD_SIZE,
    TokugiTable,
};
use playdqmj1_core::formats::tables::synthesis::{
    CHG_CONTENT_MAGIC, CHG_MNSTR_MAGIC, ChgContentTable, ChgMnstrTable, OMIAI_MAGIC, OmiaiTable,
};
use playdqmj1_core::formats::{
    MessageTable, decode_char, decode_string, encode_char, encode_string,
};

fn repeated(data: &[u8], len: usize) -> Vec<u8> {
    let mut out = data.repeat(len.div_ceil(data.len()));
    out.truncate(len);
    out
}

fn indices(seed: u8, len: usize) -> [usize; 6] {
    let last = len.saturating_sub(1);
    [0, usize::from(seed), last, len, usize::MAX / 8, usize::MAX]
}

fn magic_table(magic: [u8; 4], stride: usize, count: usize, data: &[u8]) -> Vec<u8> {
    let mut out = magic.to_vec();
    out.extend_from_slice(&u32::try_from(count).unwrap_or(u32::MAX).to_le_bytes());
    out.extend_from_slice(&repeated(data, stride * count));
    out
}

macro_rules! check_records {
    ($table:ty, $magic:expr, $stride:expr, $count:expr, $data:expr) => {
        let _ = <$table>::parse($data);
        let bytes = magic_table($magic, $stride, $count, $data);
        let table = <$table>::parse(&bytes).ok();
        assert_eq!(
            table.map(|t| (t.len(), t.is_empty())),
            Some(($count, $count == 0))
        );
        for index in indices($data[0], $count) {
            let record = table.and_then(|t| t.record(index));
            assert_eq!(record.map(<[u8]>::len), (index < $count).then_some($stride));
        }
    };
}

fn fuzz_record_tables(count: usize, data: &[u8]) {
    check_records!(BattleEnemyTable<'_>, BTL_ENMY_MAGIC, 88, count, data);
    check_records!(FieldEnemyTable<'_>, FLD_ENMY_MAGIC, 32, count, data);
    check_records!(BattleMasterTable<'_>, BTL_MSTR_MAGIC, 20, count, data);
    check_records!(FieldMasterTable<'_>, FLD_MSTR_MAGIC, 4, count, data);
    check_records!(ChgMnstrTable<'_>, CHG_MNSTR_MAGIC, 68, count, data);
    check_records!(ChgContentTable<'_>, CHG_CONTENT_MAGIC, 36, count, data);
    check_records!(OmiaiTable<'_>, OMIAI_MAGIC, 32, count, data);
}

fn fuzz_species(count: usize, data: &[u8]) {
    let _ = MonsterSpeciesTable::parse(data);
    let bytes = magic_table(ENMY_KIND_MAGIC, 136, count, data);
    let Ok(table) = MonsterSpeciesTable::parse(&bytes) else {
        return;
    };
    for species in indices(data[0], count).map(|index| table.get(index)) {
        black_box(species.map(|s| (s.species_id(), s.max_stats(), s.resistances(), s.raw())));
    }
}

fn fuzz_items_and_encounters(count: usize, data: &[u8]) {
    let _ = (ItemTable::parse(data), EncounterTable::parse(data));
    let bytes = magic_table(ITEM_MAGIC, 92, count, data);
    if let Ok(table) = ItemTable::parse(&bytes) {
        for item in indices(data[0], count).map(|index| table.get(index)) {
            black_box(item.map(|i| (i.min_effect(), i.max_effect(), i.raw())));
            black_box(item.map(|i| (i.buy_price(), i.sell_price())));
        }
    }
    let bytes = magic_table(ENCT_MAGIC, 16, count, data);
    if let Ok(table) = EncounterTable::parse(&bytes) {
        for entry in indices(data[0], count).map(|index| table.get(index)) {
            black_box(entry.map(|e| (e.map_tag().len(), e.group_id(), e.param(), e.raw())));
        }
    }
}

fn fuzz_skills(count: usize, data: &[u8]) {
    let _ = (SkillSetTable::parse(data), SkillPointTable::parse(data));
    let bytes = magic_table(SKILL_MAGIC, 240, count, data);
    if let Ok(table) = SkillSetTable::parse(&bytes) {
        for skill in indices(data[0], count).map(|index| table.get(index)) {
            black_box(skill.map(|s| (s.max_points(), s.raw())));
            black_box(skill.map(|s| indices(data[0], 10).map(|tier| s.tier_cost(tier))));
        }
    }
    let bytes = repeated(data, SKILL_POINT_LEVELS);
    if let Ok(table) = SkillPointTable::parse(&bytes) {
        black_box(indices(data[0], SKILL_POINT_LEVELS).map(|level| table.points_at_level(level)));
        assert_eq!(table.as_slice(), bytes);
    }
}

fn fuzz_tokugi(count: usize, data: &[u8]) {
    let _ = TokugiTable::parse(data);
    let bytes = repeated(data, count * TOKUGI_RECORD_SIZE);
    let Ok(table) = TokugiTable::parse(&bytes) else {
        return;
    };
    for tokugi in indices(data[0], count)
        .into_iter()
        .filter_map(|index| table.get(index))
    {
        black_box((tokugi.category(), tokugi.mp_cost(), tokugi.element()));
        black_box((tokugi.solo_enemy_min_power(), tokugi.solo_enemy_max_power()));
        black_box((tokugi.player_min_power(), tokugi.player_max_power()));
        black_box((tokugi.min_wisdom(), tokugi.max_wisdom(), tokugi.variance()));
        black_box((
            tokugi.resist_category_primary(),
            tokugi.resist_category_secondary(),
        ));
        black_box((tokugi.flags(), tokugi.damage_cap(), tokugi.tension_flags()));
    }
}

fn fuzz_growth(data: &[u8]) {
    let _ = (AbilityCurveTable::parse(data), ExperienceTable::parse(data));
    let ability = repeated(data, ABILITY_TABLE_LEN);
    let experience = repeated(data, EXP_TABLE_LEN);
    let curves = AbilityCurveTable::parse(&ability).ok();
    let levels = ExperienceTable::parse(&experience).ok();
    for curve in indices(data[0], 18) {
        for level in indices(data[data.len() - 1], 99) {
            black_box(curves.and_then(|table| table.delta(curve, level)));
            black_box(levels.and_then(|table| table.exp_for_level(curve, level)));
        }
    }
}

fn fuzz_damage(count: usize, data: &[u8]) {
    let _ = (DamageTable::parse(data), DamageItemTable::parse(data));
    let bytes = repeated(data, count * DAMAGE_RECORD_SIZE);
    if let Ok(table) = DamageTable::parse(&bytes) {
        for index in indices(data[0], table.len()) {
            assert_eq!(
                table.entry(index).is_some(),
                table.formula_index(index).is_some()
            );
        }
    }
    if let Ok(table) = DamageItemTable::parse(&bytes) {
        for index in indices(data[0], table.len()) {
            assert_eq!(
                table.record(index).is_some(),
                table.effect_flags(index).is_some()
            );
            black_box(table.formula_index(index));
        }
    }
}

fn check_ai(ai: &AiTables<'_>, data: &[u8]) {
    let (first, last) = (data[0], data[data.len() - 1]);
    let condition = u16::from_le_bytes([first, last]);
    black_box(ai.tactic_correction(first, last));
    black_box(ai.intel_allows(condition, last));
    for index in indices(first, ai.pattern_group_count()) {
        black_box((ai.action_class(index), ai.correction(index)));
        black_box(ai.pattern_rule(last, index));
        let class = u8::try_from(index).unwrap_or(u8::MAX);
        black_box(ai.pattern_rule(class, usize::from(last)));
    }
}

fn fuzz_ai_tables(count: usize, data: &[u8]) {
    let _ = AiTables::parse(data, data, data, data, data, data, data);
    let tables = AiTables {
        action: &repeated(data, AI_ACTION_LEN),
        correct: &repeated(data, AI_CORRECT_LEN),
        intel: &repeated(data, AI_INTEL_LEN),
        pattern: &repeated(data, count * AI_PATTERN_BLOCK_BYTES),
        target_ally: &repeated(data, AI_TARGET_ALLY_LEN),
        target_enemy: &repeated(data, AI_TARGET_ENEMY_LEN),
        target_item: &repeated(data, AI_TARGET_ITEM_LEN),
    };
    let parsed = AiTables::parse(
        tables.action,
        tables.correct,
        tables.intel,
        tables.pattern,
        tables.target_ally,
        tables.target_enemy,
        tables.target_item,
    );
    if let Ok(ai) = parsed {
        check_ai(&ai, data);
    }
}

fn fuzz_text(data: &[u8]) {
    let decoded = decode_string(data);
    black_box(encode_string(&decoded));
    black_box(encode_string(&String::from_utf8_lossy(data)));
    let glyphs: String = data.iter().filter_map(|&byte| decode_char(byte)).collect();
    let encoded = encode_string(&glyphs);
    assert_eq!(encoded.map(|bytes| decode_string(&bytes)), Some(glyphs));
    for &byte in data {
        assert!(decode_char(byte).is_none_or(|ch| encode_char(ch) == Some(byte)));
    }
    if let Ok(table) = MessageTable::parse(data) {
        for index in indices(data[0], table.len()) {
            assert_eq!(table.decode(index).is_some(), index < table.len());
        }
    }
}

fuzz_target!(|data: &[u8]| {
    let [count, body @ ..] = data else {
        return;
    };
    if body.is_empty() {
        return;
    }
    let count = usize::from(count & 3);
    fuzz_text(body);
    fuzz_record_tables(count, body);
    fuzz_species(count, body);
    fuzz_items_and_encounters(count, body);
    fuzz_skills(count, body);
    fuzz_tokugi(count, body);
    fuzz_growth(body);
    fuzz_damage(count, body);
    fuzz_ai_tables(count, body);
});
