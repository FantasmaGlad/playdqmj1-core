#![no_main]

use std::hint::black_box;

use libfuzzer_sys::fuzz_target;
use playdqmj1_core::formats::tables::ai::{
    AI_ACTION_LEN, AI_CORRECT_LEN, AI_INTEL_LEN, AI_PATTERN_BLOCK_BYTES, AI_PATTERN_RULES,
    AI_TARGET_ALLY_LEN, AI_TARGET_ENEMY_LEN, AI_TARGET_ITEM_LEN, AiTables,
};
use playdqmj1_core::formats::tables::encounter::{ENCT_MAGIC, EncounterTable};
use playdqmj1_core::formats::tables::growth::{
    ABILITY_TABLE_LEN, AbilityCurveTable, DAMAGE_RECORD_SIZE, DamageItemTable, DamageTable,
    EXP_TABLE_LEN, ExperienceTable,
};
use playdqmj1_core::formats::tables::item::{ITEM_MAGIC, ItemTable};
use playdqmj1_core::formats::tables::monster::{
    BTL_ENMY_MAGIC, BTL_MSTR_MAGIC, BattleEnemyTable, BattleMasterTable, ELEMENT_COUNT,
    ENMY_KIND_MAGIC, FLD_ENMY_MAGIC, FLD_MSTR_MAGIC, FieldEnemyTable, FieldMasterTable, MaxStats,
    MonsterSpeciesTable,
};
use playdqmj1_core::formats::tables::skill::{
    SKILL_BONUS_LEN, SKILL_MAGIC, SKILL_POINT_LEVELS, SkillBonusTable, SkillPointTable,
    SkillSetTable, SkillTier, TOKUGI_RECORD_SIZE, TokugiTable,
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

fn record_bytes(records: &[u8], stride: usize, index: usize) -> Option<&[u8]> {
    records.chunks_exact(stride).nth(index)
}

fn half(record: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([record[at], record[at + 1]])
}

fn signed(record: &[u8], at: usize) -> i16 {
    half(record, at).cast_signed()
}

fn word(record: &[u8], at: usize) -> u32 {
    u32::from(half(record, at)) | u32::from(half(record, at + 2)) << 16
}

fn nibble(packed: &[u8], at: usize) -> u8 {
    packed[at / 2] >> (4 * (at % 2)) & 0x0F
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
            assert_eq!(record, record_bytes(&bytes[8..], $stride, index));
        }
    };
}

fn fuzz_record_tables(count: usize, data: &[u8]) {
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
    for index in indices(data[0], count) {
        let species = table.get(index);
        let record = record_bytes(&bytes[8..], 136, index);
        assert_eq!(species.map(|s| s.raw()), record);
        assert_eq!(species.map(|s| s.library_number()), record.map(|r| r[0]));
        for element in 1..=ELEMENT_COUNT {
            let tier = species.map(|s| s.resistances()[element]);
            let written = record.map(|r| nibble(&r[0x44..0x53], element - 1));
            assert_eq!(tier, written);
        }
        let stats = record.map(|r| MaxStats {
            hp: half(r, 0x1C),
            mp: half(r, 0x1E),
            attack: half(r, 0x20),
            defense: half(r, 0x22),
            agility: half(r, 0x24),
            wisdom: half(r, 0x26),
        });
        assert_eq!(species.map(|s| s.max_stats()), stats);
        let kinds = species.map(|s| [s.family(), s.weapon_types(), s.skill_group()]);
        assert_eq!(kinds, record.map(|r| [r[4] >> 4, r[0x0C] & 0x7F, r[0x40]]));
        let traits = species.map(|s| s.innate_traits());
        let written = record.and_then(|r| r[0x0D..0x12].split(|&number| number == 0).next());
        assert_eq!(traits, written);
        let curves = species.map(|s| s.growth_curves().as_flattened());
        assert_eq!(curves, record.map(|r| &r[0x28..0x40]));
    }
}

fn fuzz_enemies(count: usize, data: &[u8]) {
    let _ = BattleEnemyTable::parse(data);
    let bytes = magic_table(BTL_ENMY_MAGIC, 88, count, data);
    let Ok(table) = BattleEnemyTable::parse(&bytes) else {
        return;
    };
    assert_eq!((table.len(), table.is_empty()), (count, count == 0));
    assert_eq!(table.iter().count(), count);
    for index in indices(data[0], count) {
        let enemy = table.get(index);
        let record = record_bytes(&bytes[8..], 88, index);
        assert_eq!(enemy.map(|e| e.raw()), record);
        assert_eq!(enemy.map(|e| e.species_id()), record.map(|r| half(r, 0)));
        assert_eq!(enemy.map(|e| e.level()), record.map(|r| r[0x30]));
        let line = |at: usize| record.map(|r| [0, 2, 4, 6, 8, 10].map(|stat| half(r, at + stat)));
        assert_eq!(enemy.map(|e| e.stats()), line(0x34));
        let offsets = enemy.map(|e| e.stat_offsets().map(i16::cast_unsigned));
        assert_eq!(offsets, line(0x44));
        let groups = enemy.map(|e| e.skill_groups());
        assert_eq!(groups, record.map(|r| [r[0x54], r[0x55], r[0x56]]));
    }
}

fn fuzz_items_and_encounters(count: usize, data: &[u8]) {
    let _ = (ItemTable::parse(data), EncounterTable::parse(data));
    let bytes = magic_table(ITEM_MAGIC, 92, count, data);
    if let Ok(table) = ItemTable::parse(&bytes) {
        for index in indices(data[0], count) {
            let item = table.get(index);
            let record = record_bytes(&bytes[8..], 92, index);
            assert_eq!(item.map(|i| i.raw()), record);
            let effects = item.map(|i| [i.use_up_chance(), i.min_effect(), i.max_effect()]);
            assert_eq!(effects, record.map(|r| [r[1], r[5], r[6]]));
            let prices = item.map(|i| (i.buy_price(), i.sell_price()));
            assert_eq!(prices, record.map(|r| (word(r, 0x0C), word(r, 0x10))));
            let kinds = item.map(|i| [i.category(), i.field_effect(), i.weapon_type()]);
            assert_eq!(kinds, record.map(|r| [r[0], r[3], r[8]]));
            let bonuses = item.map(|i| (i.taught_skill_group(), i.weapon_bonuses()));
            let line = |r: &[u8]| [0x1A, 0x1B, 0x16, 0x17, 0x18, 0x19].map(|at| r[at]);
            assert_eq!(bonuses, record.map(|r| (r[0x16], line(r))));
        }
    }
    let bytes = magic_table(ENCT_MAGIC, 16, count, data);
    if let Ok(table) = EncounterTable::parse(&bytes) {
        for index in indices(data[0], count) {
            let entry = table.get(index);
            let record = record_bytes(&bytes[8..], 16, index);
            assert_eq!(entry.map(|e| e.raw()), record);
            let fields = entry.map(|e| (e.group_id(), e.param()));
            assert_eq!(fields, record.map(|r| (half(r, 8), half(r, 10))));
            black_box(entry.map(|e| e.map_tag().len()));
        }
    }
}

fn fuzz_skills(count: usize, data: &[u8]) {
    let _ = (SkillSetTable::parse(data), SkillPointTable::parse(data));
    let bytes = magic_table(SKILL_MAGIC, 240, count, data);
    if let Ok(table) = SkillSetTable::parse(&bytes) {
        for index in indices(data[0], count) {
            let skill = table.get(index);
            let record = record_bytes(&bytes[8..], 240, index);
            assert_eq!(skill.map(|s| s.raw()), record);
            assert_eq!(skill.map(|s| s.max_points()), record.map(|r| half(r, 2)));
            for tier in indices(data[0], 10) {
                let cost = skill.and_then(|s| s.tier_cost(tier));
                let written = record.filter(|_| tier < 10).map(|r| half(r, 6 + tier * 4));
                assert_eq!(cost, written);
                let learned = skill.and_then(|s| s.tier(tier));
                let written = record.filter(|_| tier < 10).map(|r| SkillTier {
                    cost: half(r, 6 + tier * 4),
                    tokugi: half(r, 0x2C + tier * 12),
                    replaced: [0x2E, 0x30, 0x32].map(|at| half(r, at + tier * 12)),
                    effect: r[0xA4 + tier * 4],
                });
                assert_eq!(learned, written);
            }
        }
    }
    let bytes = repeated(data, SKILL_BONUS_LEN);
    assert!(SkillBonusTable::parse(&bytes[1..]).is_err());
    if let Ok(table) = SkillBonusTable::parse(&bytes) {
        for stat in indices(data[0], 6) {
            for step in indices(data[0], 10) {
                let row = if stat < 2 {
                    &bytes[..10]
                } else {
                    &bytes[12..22]
                };
                let written = row.get(step).filter(|_| stat < 6);
                assert_eq!(table.amount(stat, step).as_ref(), written);
            }
        }
    }
    let bytes = repeated(data, SKILL_POINT_LEVELS);
    if let Ok(table) = SkillPointTable::parse(&bytes) {
        for level in indices(data[0], SKILL_POINT_LEVELS) {
            let written = level.checked_sub(1).and_then(|at| bytes.get(at));
            assert_eq!(table.points_at_level(level).as_ref(), written);
        }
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
        let raw = tokugi.raw();
        let powers = [
            tokugi.solo_enemy_min_power(),
            tokugi.solo_enemy_max_power(),
            tokugi.player_min_power(),
            tokugi.player_max_power(),
            tokugi.min_wisdom(),
            tokugi.max_wisdom(),
            tokugi.variance(),
        ];
        assert_eq!(
            powers,
            [8, 10, 12, 14, 16, 18, 20].map(|at| signed(raw, at))
        );
        let kinds = [
            tokugi.category(),
            tokugi.element(),
            tokugi.resist_category_primary(),
            tokugi.resist_category_secondary(),
        ];
        assert_eq!(kinds, [raw[0], raw[22], raw[23], raw[24]]);
        let aim = [
            tokugi.target_side(),
            tokugi.target_spread(),
            tokugi.ai_restrictions(),
        ];
        assert_eq!(aim, [raw[5], raw[6], raw[25]]);
        assert_eq!(tokugi.signed_mp_cost(), signed(raw, 2));
        let limits = [
            tokugi.mp_cost(),
            tokugi.damage_cap(),
            tokugi.tension_flags(),
            tokugi.weapon_flags(),
        ];
        assert_eq!(limits, [2, 32, 34, 38].map(|at| half(raw, at)));
        assert_eq!(tokugi.flags(), word(raw, 28));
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
            let in_range = (1..=99).contains(&level);
            let delta = curves.and_then(|table| table.delta(curve, level));
            let at = (in_range && level < 99 && curve < 32).then(|| curve * 99 + level);
            assert_eq!(delta, at.map(|at| ability[at]));
            let exp = levels.and_then(|table| table.exp_for_level(curve, level));
            let at = (in_range && curve < 18).then(|| (curve * 99 + level - 1) * 4);
            assert_eq!(exp, at.map(|at| word(&experience, at)));
        }
    }
}

fn fuzz_damage(count: usize, data: &[u8]) {
    let _ = (DamageTable::parse(data), DamageItemTable::parse(data));
    let bytes = repeated(data, count * DAMAGE_RECORD_SIZE);
    if let Ok(table) = DamageTable::parse(&bytes) {
        for index in indices(data[0], table.len()) {
            let record = record_bytes(&bytes, DAMAGE_RECORD_SIZE, index);
            let fields = record.map(|r| [0, 2, 4, 6].map(|at| half(r, at)));
            assert_eq!(table.entry(index), fields);
            assert_eq!(table.formula_index(index), record.map(|r| r[0]));
            assert_eq!(table.reach(index), record.map(|r| r[4]));
        }
    }
    if let Ok(table) = DamageItemTable::parse(&bytes) {
        for index in indices(data[0], table.len()) {
            let record = record_bytes(&bytes, DAMAGE_RECORD_SIZE, index);
            assert_eq!(table.record(index), record);
            assert_eq!(table.effect_flags(index), record.map(|r| r[4]));
            assert_eq!(table.formula_index(index), record.map(|r| r[0]));
        }
    }
}

fn check_ai(ai: &AiTables<'_>, data: &[u8]) {
    let (first, last) = (data[0], data[data.len() - 1]);
    let tactic = usize::from(first) * 4 + usize::from(last.min(3));
    let correction = ai.tactic_correction(first, last);
    assert_eq!(correction, Some(signed(ai.correct, tactic * 2)));
    let condition = u16::from_le_bytes([first, last & 3]);
    let intel = usize::from(condition) * 5 + usize::from(last.min(4));
    let allowed = ai.intel.get(intel).is_some_and(|&flag| flag != 0);
    assert_eq!(ai.intel_allows(condition, last), allowed);
    for index in indices(first, AI_ACTION_LEN) {
        assert_eq!(ai.action_class(index).as_ref(), ai.action.get(index));
        let correction = (index < AI_CORRECT_LEN / 2).then(|| half(ai.correct, index * 2));
        assert_eq!(ai.correction(index), correction);
    }
    for class in [0, first & 3, last] {
        for rule in indices(last, AI_PATTERN_RULES) {
            let group = record_bytes(ai.pattern, AI_PATTERN_BLOCK_BYTES, usize::from(class));
            let written = group.and_then(|group| record_bytes(group, 6, rule));
            let written = written.map(|r| (half(r, 0), signed(r, 2), signed(r, 4)));
            let parsed = ai.pattern_rule(class, rule);
            let parsed = parsed.map(|r| (r.condition_id, r.score_if_true, r.score_if_false));
            assert_eq!(parsed, written);
        }
    }
}

fn fuzz_ai_tables(count: usize, data: &[u8]) {
    let _ = AiTables::parse(data, data, data, data, data, data, data);
    let pattern_len = count * AI_PATTERN_BLOCK_BYTES + usize::from(data[0] >> 6) * 16;
    let tables = AiTables {
        action: &repeated(data, AI_ACTION_LEN),
        correct: &repeated(data, AI_CORRECT_LEN),
        intel: &repeated(data, AI_INTEL_LEN),
        pattern: &repeated(data, pattern_len),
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
    let whole_groups = pattern_len != 0 && pattern_len.is_multiple_of(AI_PATTERN_BLOCK_BYTES);
    assert_eq!(parsed.is_ok(), whole_groups);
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
        let mut messages: Vec<_> = data.split(|&byte| byte == 0xFF).collect();
        messages.pop_if(|last| last.is_empty());
        let parsed: Vec<_> = (0..table.len()).filter_map(|at| table.raw(at)).collect();
        assert_eq!(parsed, messages);
        for index in indices(data[0], table.len()) {
            let written = messages.get(index).map(|raw| decode_string(raw));
            assert_eq!(table.decode(index), written);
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
    fuzz_enemies(count, body);
    fuzz_items_and_encounters(count, body);
    fuzz_skills(count, body);
    fuzz_tokugi(count, body);
    fuzz_growth(body);
    fuzz_damage(count, body);
    fuzz_ai_tables(count, body);
});
