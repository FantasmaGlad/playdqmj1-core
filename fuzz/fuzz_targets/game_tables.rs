#![no_main]

use libfuzzer_sys::fuzz_target;
use playdqmj1_core::formats::tables::ai::{
    AI_ACTION_LEN, AI_CORRECT_LEN, AI_INTEL_LEN, AI_PATTERN_STRIDE, AI_TARGET_ALLY_LEN,
    AI_TARGET_ENEMY_LEN, AI_TARGET_ITEM_LEN, AiTables,
};
use playdqmj1_core::formats::tables::encounter::EncounterTable;
use playdqmj1_core::formats::tables::growth::{
    AbilityCurveTable, DAMAGE_RECORD_SIZE, DamageItemTable, DamageTable, ExperienceTable,
};
use playdqmj1_core::formats::tables::item::ItemTable;
use playdqmj1_core::formats::tables::monster::{
    BattleEnemyTable, BattleMasterTable, FieldEnemyTable, FieldMasterTable, MonsterSpeciesTable,
};
use playdqmj1_core::formats::tables::skill::{SkillPointTable, SkillSetTable, TokugiTable};
use playdqmj1_core::formats::tables::synthesis::{ChgContentTable, ChgMnstrTable, OmiaiTable};
use playdqmj1_core::formats::{MessageTable, decode_string};

fn fill_from(dst: &mut [u8], src: &[u8], seed: usize) {
    if src.is_empty() {
        return;
    }
    for (idx, slot) in dst.iter_mut().enumerate() {
        *slot = src[(seed.wrapping_add(idx)) % src.len()];
    }
}

fn fuzz_ai_tables(data: &[u8]) {
    let _ = AiTables::parse(data, data, data, data, data, data, data);
    let mut action = [0u8; AI_ACTION_LEN];
    let mut correct = [0u8; AI_CORRECT_LEN];
    let mut intel = [0u8; AI_INTEL_LEN];
    let mut target_ally = [0u8; AI_TARGET_ALLY_LEN];
    let mut target_enemy = [0u8; AI_TARGET_ENEMY_LEN];
    let mut target_item = [0u8; AI_TARGET_ITEM_LEN];
    fill_from(&mut action, data, 0);
    fill_from(&mut correct, data, 1);
    fill_from(&mut intel, data, 2);
    fill_from(&mut target_ally, data, 3);
    fill_from(&mut target_enemy, data, 4);
    fill_from(&mut target_item, data, 5);
    let aligned_len = data.len() - (data.len() % AI_PATTERN_STRIDE);
    if aligned_len > 0 {
        let pattern = &data[..aligned_len];
        if let Ok(ai) = AiTables::parse(
            &action,
            &correct,
            &intel,
            pattern,
            &target_ally,
            &target_enemy,
            &target_item,
        ) {
            let b0 = data[0];
            let b1 = data.get(1).copied().unwrap_or(0);
            let _ = ai.action_class(usize::from(b0));
            let _ = ai.correction(usize::from(b0));
            let _ = ai.tactic_correction(b0, b1);
            let _ = ai.intel_allows(u16::from(b0), b1);
            let _ = ai.pattern_record(usize::from(b0));
            let _ = ai.pattern_record(usize::MAX / AI_PATTERN_STRIDE);
            let _ = ai.pattern_rule(b0, usize::from(b1));
        }
    }
}

fuzz_target!(|data: &[u8]| {
    let _ = MonsterSpeciesTable::parse(data);
    let _ = BattleEnemyTable::parse(data);
    let _ = FieldEnemyTable::parse(data);
    let _ = BattleMasterTable::parse(data);
    let _ = FieldMasterTable::parse(data);
    let _ = SkillSetTable::parse(data);
    let _ = TokugiTable::parse(data);
    let _ = SkillPointTable::parse(data);
    let _ = ItemTable::parse(data);
    let _ = AbilityCurveTable::parse(data);
    let _ = ExperienceTable::parse(data);
    if let Ok(dmg) = DamageTable::parse(data) {
        let _ = dmg.entry(0);
        let _ = dmg.entry(usize::MAX / DAMAGE_RECORD_SIZE);
    }
    if let Ok(ditem) = DamageItemTable::parse(data) {
        let _ = ditem.record(0);
        let _ = ditem.record(usize::MAX / DAMAGE_RECORD_SIZE);
        let _ = ditem.effect_flags(usize::MAX / DAMAGE_RECORD_SIZE);
    }
    fuzz_ai_tables(data);
    let _ = ChgMnstrTable::parse(data);
    let _ = ChgContentTable::parse(data);
    let _ = OmiaiTable::parse(data);
    let _ = EncounterTable::parse(data);
    let _ = decode_string(data);
    if let Ok(table) = MessageTable::parse(data) {
        let _ = table.decode(0);
    }
});
