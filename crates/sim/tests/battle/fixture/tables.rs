use playdqmj1_formats::tables::ai::AiTables;
use playdqmj1_formats::tables::growth::{DamageItemTable, DamageTable};
use playdqmj1_formats::tables::item::ItemTable;
use playdqmj1_formats::tables::skill::TokugiTable;
use playdqmj1_sim::BattleRules;

use super::Fault;
use super::aims::AIMS;
use super::catalog::{ITEMS, SKILLS};
use super::minds::{action_classes, corrections, patterns};

pub const UNSUPPORTED_FORMULA: u8 = 250;
const INTEL_SIZE: usize = 2_560;

#[derive(Clone, Copy)]
pub struct SkillRow {
    pub id: u8,
    pub formula: u8,
    pub reach: u8,
    pub side: u8,
    pub spread: bool,
    pub cost: i16,
    pub kind: u8,
    pub enemy: [i16; 2],
    pub player: [i16; 2],
    pub wisdom: [i16; 2],
    pub variance: i16,
    pub element: u8,
    pub categories: [u8; 2],
    pub flags: u32,
    pub cap: u16,
    pub tension: u16,
    pub weapon: u16,
}

#[derive(Clone, Copy)]
pub struct ItemRow {
    pub id: u8,
    pub formula: u8,
    pub reach: u8,
    pub span: [u8; 2],
    pub use_up: u8,
}

pub struct Tables {
    pub damage: Vec<u8>,
    pub tokugi: Vec<u8>,
    pub damage_items: Vec<u8>,
    pub items: Vec<u8>,
    pub aims_by_wit: Vec<u8>,
    pub aims_by_instinct: Vec<u8>,
    pub action: Vec<u8>,
    pub correct: Vec<u8>,
    pub intel: Vec<u8>,
    pub pattern: Vec<u8>,
}

fn write_halves(record: &mut [u8], offset: usize, values: &[i16]) {
    for (slot, value) in record[offset..]
        .as_chunks_mut::<2>()
        .0
        .iter_mut()
        .zip(values)
    {
        slot.copy_from_slice(&value.to_le_bytes());
    }
}

fn write_skill(damage: &mut [u8], tokugi: &mut [u8], row: &SkillRow) {
    let id = usize::from(row.id);
    damage[id * 8] = row.formula;
    damage[id * 8 + 4] = row.reach;
    let record = &mut tokugi[id * 40..id * 40 + 40];
    record[4] = row.kind;
    record[5] = row.side;
    record[6] = u8::from(row.spread);
    write_halves(record, 2, &[row.cost]);
    write_halves(record, 8, &row.enemy);
    write_halves(record, 12, &row.player);
    write_halves(record, 16, &row.wisdom);
    write_halves(record, 20, &[row.variance]);
    record[22] = row.element;
    record[23..25].copy_from_slice(&row.categories);
    record[28..32].copy_from_slice(&row.flags.to_le_bytes());
    record[32..34].copy_from_slice(&row.cap.to_le_bytes());
    record[34..36].copy_from_slice(&row.tension.to_le_bytes());
    record[38..40].copy_from_slice(&row.weapon.to_le_bytes());
}

impl Tables {
    pub fn synthetic() -> Self {
        let mut damage = vec![0u8; 256 * 8];
        for record in damage.as_chunks_mut::<8>().0 {
            record[0] = UNSUPPORTED_FORMULA;
        }
        let mut tokugi = vec![0u8; 256 * 40];
        for row in SKILLS {
            write_skill(&mut damage, &mut tokugi, row);
        }
        let mut damage_items = vec![0u8; 32 * 8];
        for record in damage_items.as_chunks_mut::<8>().0 {
            record[0] = UNSUPPORTED_FORMULA;
        }
        let mut items = vec![0u8; 8 + 32 * 92];
        items[..4].copy_from_slice(b"ITEM");
        items[4..8].copy_from_slice(&32u32.to_le_bytes());
        for row in ITEMS {
            let id = usize::from(row.id);
            damage_items[id * 8] = row.formula;
            damage_items[id * 8 + 4] = row.reach;
            let record = &mut items[8 + id * 92..];
            record[1] = row.use_up;
            record[5..7].copy_from_slice(&row.span);
            record[0x15] = u8::from(row.reach != 0);
        }
        let mut aims_by_wit = vec![0u8; 1_280];
        let mut aims_by_instinct = vec![0u8; 768];
        for (id, by_wit, by_instinct) in AIMS {
            let id = usize::from(*id);
            aims_by_wit[id * 5..id * 5 + 5].copy_from_slice(by_wit);
            aims_by_instinct[id * 3..id * 3 + 3].copy_from_slice(by_instinct);
        }
        Self {
            damage,
            tokugi,
            damage_items,
            items,
            aims_by_wit,
            aims_by_instinct,
            action: action_classes(),
            correct: corrections(),
            intel: vec![1; INTEL_SIZE],
            pattern: patterns(),
        }
    }

    pub fn minds(&self) -> Result<AiTables<'_>, Fault> {
        Ok(AiTables::parse(
            &self.action,
            &self.correct,
            &self.intel,
            &self.pattern,
            &self.aims_by_wit,
            &self.aims_by_instinct,
            &[0; 32],
        )?)
    }

    pub fn rules(&self) -> Result<BattleRules<'_>, Fault> {
        Ok(BattleRules::new(
            DamageTable::parse(&self.damage)?,
            TokugiTable::parse(&self.tokugi)?,
            &self.minds()?,
        )?
        .with_items(
            DamageItemTable::parse(&self.damage_items)?,
            ItemTable::parse(&self.items)?,
        ))
    }
}
