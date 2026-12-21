use playdqmj1_formats::tables::growth::{DamageItemTable, DamageTable};
use playdqmj1_formats::tables::item::ItemTable;
use playdqmj1_formats::tables::skill::TokugiTable;
use playdqmj1_sim::{BattleRules, Combatant, CombatantFlags};

pub struct Tables {
    damage: Vec<u8>,
    tokugi: Vec<u8>,
    damage_items: Vec<u8>,
    items: Vec<u8>,
}

impl Tables {
    pub fn synthetic() -> Self {
        let mut damage = vec![0u8; 256 * 8];
        for (tokugi, formula) in [
            (1, 2),
            (2, 99),
            (39, 39),
            (40, 40),
            (41, 41),
            (191, 191),
            (200, 200),
            (218, 1),
            (220, 177),
        ] {
            damage[tokugi * 8] = formula;
        }

        let mut tokugi = vec![0u8; 256 * 40];
        tokugi[28..32].copy_from_slice(&0x03B1_EF61u32.to_le_bytes());
        tokugi[32..34].copy_from_slice(&9999u16.to_le_bytes());
        tokugi[34..36].copy_from_slice(&3u16.to_le_bytes());
        let frizz = &mut tokugi[40..80];
        frizz[2..4].copy_from_slice(&2u16.to_le_bytes());
        frizz[12..14].copy_from_slice(&12i16.to_le_bytes());
        frizz[14..16].copy_from_slice(&99i16.to_le_bytes());
        frizz[16..18].copy_from_slice(&50i16.to_le_bytes());
        frizz[18..20].copy_from_slice(&499i16.to_le_bytes());
        frizz[20..22].copy_from_slice(&2i16.to_le_bytes());
        frizz[22..25].copy_from_slice(&[1, 5, 5]);
        frizz[28..32].copy_from_slice(&0x0275_D842u32.to_le_bytes());
        frizz[32..34].copy_from_slice(&307u16.to_le_bytes());
        frizz[34..36].copy_from_slice(&3u16.to_le_bytes());
        tokugi[218 * 40 + 28..218 * 40 + 32].copy_from_slice(&0x0002_0810u32.to_le_bytes());
        tokugi[220 * 40 + 28..220 * 40 + 32].copy_from_slice(&0x0002_0800u32.to_le_bytes());

        let mut damage_items = vec![0u8; 16 * 8];
        let mut items = vec![0u8; 8 + 16 * 92];
        items[0..4].copy_from_slice(b"ITEM");
        items[4..8].copy_from_slice(&16u32.to_le_bytes());
        for (item, formula, min, max) in [(0, 191, 30, 40), (1, 197, 10, 10), (2, 201, 15, 25)] {
            damage_items[item * 8] = formula;
            items[8 + item * 92 + 5] = min;
            items[8 + item * 92 + 6] = max;
        }
        Self {
            damage,
            tokugi,
            damage_items,
            items,
        }
    }

    pub fn rules(&self) -> Result<BattleRules<'_>, String> {
        Ok(BattleRules::new(
            DamageTable::parse(&self.damage).map_err(|e| format!("{e}"))?,
            TokugiTable::parse(&self.tokugi).map_err(|e| format!("{e}"))?,
        )
        .with_items(
            DamageItemTable::parse(&self.damage_items).map_err(|e| format!("{e}"))?,
            ItemTable::parse(&self.items).map_err(|e| format!("{e}"))?,
        ))
    }
}

pub fn unit(side: u8, hp: u16, atk: u16, def: u16, agi: u16) -> Combatant {
    Combatant {
        flags: CombatantFlags::new(CombatantFlags::ACTIVE),
        side,
        level: 5,
        hp,
        max_hp: hp,
        initial_hp: hp,
        mp: 20,
        max_mp: 20,
        attack: atk,
        defense: def,
        agility: agi,
        wisdom: 20,
        scout_rate: 100,
        ..Combatant::default()
    }
}
