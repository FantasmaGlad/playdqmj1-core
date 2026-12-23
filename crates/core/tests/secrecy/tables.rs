use playdqmj1_core::formats::tables::growth::{DamageItemTable, DamageTable};
use playdqmj1_core::formats::tables::item::ItemTable;
use playdqmj1_core::formats::tables::skill::TokugiTable;
use playdqmj1_core::sim::BattleRules;

use crate::Fault;

const BLOW: u32 = 1 | 1 << 5 | 1 << 6 | 1 << 8 | 1 << 9 | 1 << 10 | 1 << 16;
const SPELL: u32 = 1 << 1 | 1 << 12;
const BREATH: u32 = 1 << 3;
const STANCE: u32 = 1 << 4;

const OWN: u8 = 0;
const ALLY: u8 = 1;
const FOE: u8 = 2;

const ONE: u8 = 0;
const EACH: u8 = 1;
const SIDE: u8 = 3;

struct SkillRow {
    id: u8,
    formula: u8,
    aim: u8,
    reach: u8,
    cost: i16,
    flags: u32,
}

const fn skill(id: u8, formula: u8, aim: u8, reach: u8, cost: i16, flags: u32) -> SkillRow {
    SkillRow {
        id,
        formula,
        aim,
        reach,
        cost,
        flags,
    }
}

const SKILLS: [SkillRow; 26] = [
    skill(0, 0, FOE, ONE, 0, BLOW),
    skill(1, 2, FOE, ONE, 5, SPELL),
    skill(32, 29, ALLY, ONE, 4, SPELL),
    skill(34, 31, ALLY, ONE, 9, SPELL),
    skill(35, 32, ALLY, SIDE, 8, SPELL),
    skill(37, 34, ALLY, ONE, -2, 0),
    skill(38, 35, ALLY, ONE, -1, 0),
    skill(39, 36, ALLY, ONE, 7, SPELL),
    skill(40, 37, ALLY, ONE, 11, SPELL),
    skill(61, 58, FOE, ONE, 3, SPELL),
    skill(63, 60, FOE, ONE, 0, SPELL),
    skill(66, 63, OWN, ONE, 6, 0),
    skill(72, 69, FOE, SIDE, 3, BREATH),
    skill(154, 148, FOE, EACH, 2, 0),
    skill(155, 149, FOE, EACH, 2, BREATH),
    skill(156, 150, FOE, EACH, 2, BREATH),
    skill(158, 152, FOE, ONE, 2, 0),
    skill(183, 171, OWN, ONE, 5, 0),
    skill(188, 173, ALLY, ONE, 4, SPELL),
    skill(218, 1, OWN, ONE, 0, STANCE),
    skill(220, 177, OWN, ONE, 0, 0),
    skill(233, 0, ALLY, ONE, 0, BLOW),
    skill(234, 0, FOE, ONE, 0, BLOW),
    skill(235, 180, OWN, ONE, 0, 0),
    skill(244, 189, ALLY, EACH, 0, 0),
    skill(245, 190, ALLY, SIDE, 0, SPELL),
];

pub const CASTABLE: [u8; 18] = [
    1, 32, 34, 35, 37, 38, 39, 40, 61, 63, 66, 72, 154, 155, 156, 158, 183, 188,
];

const ITEMS: [(u8, u8, [u8; 2], u8); 5] = [
    (1, 192, [30, 40], 100),
    (6, 197, [10, 25], 100),
    (8, 199, [0, 0], 30),
    (9, 200, [0, 0], 100),
    (10, 39, [0, 0], 100),
];

pub const USABLE: [u8; 5] = [1, 6, 8, 9, 10];

const UNKNOWN_FORMULA: u8 = 250;

pub struct Tables {
    damage: Vec<u8>,
    tokugi: Vec<u8>,
    damage_items: Vec<u8>,
    items: Vec<u8>,
}

fn unknown_formulas(count: usize) -> Vec<u8> {
    [UNKNOWN_FORMULA, 0, 0, 0, 0, 0, 0, 0].repeat(count)
}

impl Tables {
    pub fn new() -> Self {
        let mut damage = unknown_formulas(256);
        let mut tokugi = vec![0; 256 * 40];
        for row in SKILLS {
            let id = usize::from(row.id);
            damage[id * 8] = row.formula;
            damage[id * 8 + 4] = row.reach;
            let record = &mut tokugi[id * 40..][..40];
            record[2..4].copy_from_slice(&row.cost.to_le_bytes());
            record[5] = row.aim;
            record[6] = u8::from(row.reach != ONE);
            record[12] = 60;
            record[14] = 90;
            record[22] = 14;
            record[23..25].copy_from_slice(&[1, 1]);
            record[28..32].copy_from_slice(&row.flags.to_le_bytes());
            record[32..34].copy_from_slice(&u16::MAX.to_le_bytes());
        }
        let mut damage_items = unknown_formulas(32);
        let mut items = b"ITEM\x20\0\0\0".to_vec();
        items.resize(8 + 32 * 92, 0);
        for (id, formula, span, use_up) in ITEMS {
            let id = usize::from(id);
            damage_items[id * 8] = formula;
            let record = &mut items[8 + id * 92..][..92];
            record[1] = use_up;
            record[5..7].copy_from_slice(&span);
        }
        Self {
            damage,
            tokugi,
            damage_items,
            items,
        }
    }

    pub fn rules(&self) -> Result<BattleRules<'_>, Fault> {
        let damage = DamageTable::parse(&self.damage)?;
        let rules = BattleRules::new(damage, TokugiTable::parse(&self.tokugi)?)?;
        Ok(rules.with_items(
            DamageItemTable::parse(&self.damage_items)?,
            ItemTable::parse(&self.items)?,
        ))
    }
}
