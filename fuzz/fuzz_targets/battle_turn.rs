#![no_main]

use libfuzzer_sys::fuzz_target;
use playdqmj1_core::formats::tables::ai::AiTables;
use playdqmj1_core::formats::tables::growth::{DamageItemTable, DamageTable};
use playdqmj1_core::formats::tables::item::ItemTable;
use playdqmj1_core::formats::tables::skill::TokugiTable;
use playdqmj1_core::sim::{
    ActionKind, AiCandidate, BattleMode, BattlePrng, BattleRules, BattleState, Combatant,
    CombatantFlags, EventBuffer, MAX_SLOTS, PrngState, SlotAction, StatusFlags,
    resolve_ordered_turn, resolve_scout_attempt, select_ai_action,
};

struct Cursor<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Cursor<'a> {
    fn byte(&mut self) -> u8 {
        let out = self.data.get(self.pos).copied().unwrap_or(0);
        self.pos = self.pos.saturating_add(1);
        out
    }

    fn half(&mut self) -> u16 {
        u16::from_le_bytes([self.byte(), self.byte()])
    }

    fn word(&mut self) -> u32 {
        u32::from_le_bytes([self.byte(), self.byte(), self.byte(), self.byte()])
    }
}

fn build_synthetic_catalog() -> (Vec<u8>, Vec<u8>, Vec<u8>, Vec<u8>) {
    let mut dmg = vec![0u8; 256 * 8];
    dmg[8] = 2;
    dmg[39 * 8] = 39;
    dmg[40 * 8] = 40;
    dmg[41 * 8] = 41;
    dmg[218 * 8] = 1;
    dmg[220 * 8] = 177;

    let mut tok = vec![0u8; 256 * 40];
    tok[28..32].copy_from_slice(&0x03B1_EF61u32.to_le_bytes());
    tok[32..34].copy_from_slice(&9999u16.to_le_bytes());
    tok[34..36].copy_from_slice(&3u16.to_le_bytes());
    tok[40 + 2..40 + 4].copy_from_slice(&2u16.to_le_bytes());
    tok[40 + 12..40 + 14].copy_from_slice(&12i16.to_le_bytes());
    tok[40 + 14..40 + 16].copy_from_slice(&99i16.to_le_bytes());
    tok[40 + 16..40 + 18].copy_from_slice(&50i16.to_le_bytes());
    tok[40 + 18..40 + 20].copy_from_slice(&499i16.to_le_bytes());
    tok[40 + 20..40 + 22].copy_from_slice(&2i16.to_le_bytes());
    tok[40 + 22] = 1;
    tok[40 + 23] = 5;
    tok[40 + 24] = 5;
    tok[40 + 28..40 + 32].copy_from_slice(&0x0275_D842u32.to_le_bytes());
    tok[40 + 32..40 + 34].copy_from_slice(&307u16.to_le_bytes());
    tok[40 + 34..40 + 36].copy_from_slice(&3u16.to_le_bytes());

    let mut ditem = vec![0u8; 16 * 8];
    ditem[0] = 191;
    ditem[8] = 197;
    ditem[16] = 201;

    let mut items = vec![0u8; 8 + 16 * 92];
    items[0..4].copy_from_slice(b"ITEM");
    items[4..8].copy_from_slice(&16u32.to_le_bytes());
    items[8 + 5] = 30;
    items[8 + 6] = 40;
    items[8 + 92 + 5] = 0;
    items[8 + 92 + 6] = 0;
    items[8 + 184 + 5] = 10;
    items[8 + 184 + 6] = 20;
    (dmg, tok, ditem, items)
}

fn build_state(cur: &mut Cursor<'_>) -> BattleState {
    let mut state = BattleState {
        mode: BattleMode::from_raw(cur.byte()),
        turn: u16::from(cur.byte()),
        player_side_bit: 0,
        enemy_side_bit: 4,
        prng: BattlePrng::new(
            PrngState::new(cur.word(), cur.word()),
            PrngState::new(cur.word(), cur.word()),
        ),
        combatants: [Combatant::default(); MAX_SLOTS],
    };
    for (idx, slot) in state.combatants.iter_mut().enumerate() {
        let max_hp = cur.half().clamp(1, 999);
        let max_mp = cur.half().min(999);
        *slot = Combatant {
            flags: CombatantFlags::new(cur.byte() | CombatantFlags::ACTIVE),
            status: StatusFlags::new(u16::from(cur.byte()) & 0x7F),
            side: if idx < 4 { 0 } else { 1 },
            level: cur.byte().clamp(1, 99),
            hp: cur.half().min(max_hp),
            max_hp,
            initial_hp: max_hp,
            mp: cur.half().min(max_mp),
            max_mp,
            attack: cur.half().min(999),
            defense: cur.half().min(999),
            agility: cur.half().min(999),
            wisdom: cur.half().min(999),
            tension_stage: cur.byte() % 5,
            scout_rate: cur.byte(),
            ai_tactic: cur.byte() % 4,
            ai_intel: cur.byte() % 5,
            evasion_tier: cur.byte() % 3,
            crit_denom: match cur.byte() % 3 {
                0 => 21,
                1 => 25,
                _ => 32,
            },
            status_turns: [
                cur.byte() % 4,
                cur.byte() % 4,
                cur.byte() % 4,
                cur.byte() % 2,
            ],
            ..Combatant::default()
        };
    }
    state
}

fn decode_action(cur: &mut Cursor<'_>, idx: usize) -> SlotAction {
    let actor = u8::try_from(idx % MAX_SLOTS).unwrap_or(0);
    let target = cur.byte() % 8;
    let kind = match cur.byte() % 7 {
        0 => ActionKind::Attack,
        1 => ActionKind::Defend,
        2 => ActionKind::PsycheUp,
        3 => ActionKind::Skill(1),
        4 => ActionKind::Skill(39 + (cur.byte() % 3)),
        5 => ActionKind::Item(cur.byte() % 3),
        _ => ActionKind::Attack,
    };
    SlotAction {
        actor,
        target,
        kind,
        critical: (cur.byte() & 1) != 0,
    }
}

fuzz_target!(|data: &[u8]| {
    let (dmg_raw, tok_raw, ditem_raw, item_raw) = build_synthetic_catalog();
    let (Ok(dmg), Ok(tok), Ok(ditem), Ok(items)) = (
        DamageTable::parse(&dmg_raw),
        TokugiTable::parse(&tok_raw),
        DamageItemTable::parse(&ditem_raw),
        ItemTable::parse(&item_raw),
    ) else {
        return;
    };
    let ai_action = [0u8; 256];
    let ai_correct = [0u8; 2_048];
    let ai_intel = [1u8; 2_560];
    let ai_pattern = [0xFFu8; 240];
    let ai_ally = [0u8; 1_280];
    let ai_enemy = [0u8; 768];
    let ai_item = [0u8; 32];
    let Ok(ai) = AiTables::parse(
        &ai_action,
        &ai_correct,
        &ai_intel,
        &ai_pattern,
        &ai_ally,
        &ai_enemy,
        &ai_item,
    ) else {
        return;
    };
    let rules = BattleRules::new(dmg, tok)
        .with_items(ditem, items)
        .with_ai(ai);

    let mut cur = Cursor { data, pos: 0 };
    let base = build_state(&mut cur);
    let action_count = usize::from(cur.byte() % 9);
    let mut actions = [SlotAction {
        actor: 0,
        target: 4,
        kind: ActionKind::Attack,
        critical: false,
    }; MAX_SLOTS];
    for (idx, slot) in actions.iter_mut().take(action_count).enumerate() {
        *slot = decode_action(&mut cur, idx);
    }

    let mut s1 = base;
    let mut s2 = base;
    let mut ev1 = EventBuffer::new();
    let mut ev2 = EventBuffer::new();
    let r1 = resolve_ordered_turn(&mut s1, &actions[..action_count], &rules, &mut ev1);
    let r2 = resolve_ordered_turn(&mut s2, &actions[..action_count], &rules, &mut ev2);
    assert_eq!(r1, r2);
    assert_eq!(s1, s2);
    assert_eq!(ev1, ev2);
    for unit in &s1.combatants {
        assert!(unit.hp <= unit.max_hp);
        assert!(unit.mp <= unit.max_mp);
    }

    let mut s_scout = base;
    let mut ev_scout = EventBuffer::new();
    let _ = resolve_scout_attempt(
        &mut s_scout,
        &[0, 1, 2],
        4,
        u16::from(cur.byte() % 4),
        &rules,
        &mut ev_scout,
    );

    let mut cands = [
        AiCandidate {
            tokugi_id: 0,
            target: 4,
            score: 0,
        },
        AiCandidate {
            tokugi_id: 1,
            target: 4,
            score: 0,
        },
        AiCandidate {
            tokugi_id: 218,
            target: 0,
            score: 0,
        },
    ];
    let mut prng = base.prng;
    let _ = select_ai_action(&ai, &rules, &base, 0, &mut cands, &mut prng);
});
