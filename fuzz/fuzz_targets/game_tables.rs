#![no_main]

use libfuzzer_sys::fuzz_target;
use playdqmj1_core::formats::tables::encounter::EncounterTable;
use playdqmj1_core::formats::tables::growth::{
    AbilityCurveTable, DamageItemTable, DamageTable, ExperienceTable,
};
use playdqmj1_core::formats::tables::item::ItemTable;
use playdqmj1_core::formats::tables::monster::{
    BattleEnemyTable, BattleMasterTable, FieldEnemyTable, FieldMasterTable, MonsterSpeciesTable,
};
use playdqmj1_core::formats::tables::skill::{SkillPointTable, SkillSetTable, TokugiTable};
use playdqmj1_core::formats::tables::synthesis::{ChgContentTable, ChgMnstrTable, OmiaiTable};
use playdqmj1_core::formats::{MessageTable, decode_string};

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
    let _ = DamageTable::parse(data);
    let _ = DamageItemTable::parse(data);
    let _ = ChgMnstrTable::parse(data);
    let _ = ChgContentTable::parse(data);
    let _ = OmiaiTable::parse(data);
    let _ = EncounterTable::parse(data);
    let _ = decode_string(data);
    if let Ok(table) = MessageTable::parse(data) {
        let _ = table.decode(0);
    }
});
