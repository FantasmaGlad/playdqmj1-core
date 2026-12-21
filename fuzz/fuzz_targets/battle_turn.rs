#![no_main]

use libfuzzer_sys::fuzz_target;
use playdqmj1_core::formats::tables::ai::AiTables;
use playdqmj1_core::formats::tables::growth::{DamageItemTable, DamageTable};
use playdqmj1_core::formats::tables::item::ItemTable;
use playdqmj1_core::formats::tables::skill::TokugiTable;
use playdqmj1_core::proto::types::MAX_STAT_VALUE;
use playdqmj1_core::sim::{
    ActionKind, AiCandidate, BattleEvent, BattleMode, BattlePrng, BattleRules, BattleState,
    Combatant, CombatantFlags, EventBuffer, MAX_SLOTS, PrngState, SlotAction, StatStages,
    StatusFlags, resolve_ordered_turn, resolve_scout_attempt, select_ai_action, validate_action,
};

const MAX_PLAN: usize = MAX_SLOTS + 1;
const AI_CLASSES: u8 = 2;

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

    fn stat(&mut self) -> u16 {
        self.half() % (MAX_STAT_VALUE + 1)
    }

    fn stage(&mut self) -> i8 {
        i8::try_from(self.byte() % 5).unwrap_or(2) - 2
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
    dmg[191 * 8] = 191;
    dmg[192 * 8] = 99;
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

fn mutate_spell(cur: &mut Cursor<'_>, tok: &mut [u8]) {
    if cur.byte().is_multiple_of(2) {
        return;
    }
    let spell = &mut tok[40..80];
    spell[2] = cur.byte();
    for byte in &mut spell[8..36] {
        *byte = cur.byte();
    }
}

fn build_combatant(cur: &mut Cursor<'_>, side: u8) -> Combatant {
    let max_hp = cur.stat().max(1);
    let max_mp = cur.stat();
    let mut resistances = [1u8; 20];
    for tier in &mut resistances {
        *tier = cur.byte() % 8;
    }
    Combatant {
        flags: CombatantFlags::new(cur.byte()),
        status: StatusFlags::new(u16::from(cur.byte()) & 0x7F),
        stat_stages: StatStages {
            attack: cur.stage(),
            defense: cur.stage(),
            agility: cur.stage(),
            wisdom: cur.stage(),
        },
        side,
        level: cur.byte().clamp(1, 99),
        hp: cur.half() % (max_hp + 1),
        max_hp,
        initial_hp: cur.half() % (max_hp + 1),
        mp: cur.half() % (max_mp + 1),
        max_mp,
        attack: cur.stat(),
        defense: cur.stat(),
        agility: cur.stat(),
        wisdom: cur.stat(),
        resistances,
        barrier_level: cur.byte() % 3,
        tension_stage: cur.byte() % 5,
        scout_rate: cur.byte(),
        ai_tactic: cur.byte() % 4,
        ai_intel: cur.byte() % 5,
        evasion_tier: cur.byte() % 3,
        crit_denom: [21, 25, 32][usize::from(cur.byte() % 3)],
        status_turns: [cur.byte(), cur.byte(), cur.byte(), cur.byte()],
        ..Combatant::default()
    }
}

fn build_state(cur: &mut Cursor<'_>) -> BattleState {
    let mut state = BattleState {
        mode: BattleMode::from_raw(cur.byte()),
        turn: cur.half(),
        player_side_bit: 0,
        enemy_side_bit: 4,
        prng: BattlePrng::new(
            PrngState::new(cur.word(), cur.word()),
            PrngState::new(cur.word(), cur.word()),
        ),
        combatants: [Combatant::default(); MAX_SLOTS],
    };
    for (idx, slot) in state.combatants.iter_mut().enumerate() {
        *slot = build_combatant(cur, u8::from(idx >= MAX_SLOTS / 2));
    }
    state
}

fn decode_action(cur: &mut Cursor<'_>, idx: usize) -> SlotAction {
    let shift = if cur.byte().is_multiple_of(16) {
        cur.byte()
    } else {
        0
    };
    let kind = match cur.byte() % 8 {
        0 => ActionKind::Defend,
        1 => ActionKind::PsycheUp,
        2 | 3 => ActionKind::Skill(1),
        4 => ActionKind::Skill(39 + (cur.byte() % 3)),
        5 => ActionKind::Item(cur.byte() % 4),
        6 => ActionKind::Skill(cur.byte()),
        _ => ActionKind::Attack,
    };
    SlotAction {
        actor: u8::try_from(idx).unwrap_or(0).wrapping_add(shift),
        target: cur.byte() % 9,
        kind,
        critical: (cur.byte() & 1) != 0,
    }
}

fn check_turn(base: &BattleState, plan: &[SlotAction], rules: &BattleRules<'_>) {
    let mut before = EventBuffer::new();
    let _ = before.push(BattleEvent::default());
    let (mut s1, mut s2) = (*base, *base);
    let (mut ev1, mut ev2) = (before, before);
    let r1 = resolve_ordered_turn(&mut s1, plan, rules, &mut ev1);
    let r2 = resolve_ordered_turn(&mut s2, plan, rules, &mut ev2);
    assert_eq!(r1, r2);
    assert_eq!(s1, s2);
    assert_eq!(ev1, ev2);
    if r1.is_err() {
        assert_eq!(s1, *base);
        assert_eq!(ev1, before);
    }
    for unit in &s1.combatants {
        assert!(unit.hp <= unit.max_hp);
        assert!(unit.mp <= unit.max_mp);
    }
}

fn check_validated_turn(base: &BattleState, plan: &[SlotAction], rules: &BattleRules<'_>) {
    let mut acting = [false; MAX_SLOTS];
    let mut valid = Vec::with_capacity(plan.len());
    for action in plan {
        let verdict = validate_action(base, action, rules);
        if !rules.supports_action(action.kind) {
            assert!(verdict.is_err());
        }
        if verdict.is_ok() && !acting[usize::from(action.actor)] {
            acting[usize::from(action.actor)] = true;
            valid.push(*action);
        }
    }
    let mut state = *base;
    let resolved = resolve_ordered_turn(&mut state, &valid, rules, &mut EventBuffer::new());
    assert!(resolved.is_ok(), "{resolved:?}");
}

fn check_scouting(base: &BattleState, owned: u16, rules: &BattleRules<'_>) {
    let mut state = *base;
    let mut events = EventBuffer::new();
    if resolve_scout_attempt(&mut state, &[0, 1, 2], 4, owned, rules, &mut events).is_err() {
        assert_eq!(state, *base);
        assert!(events.as_slice().is_empty());
    }
}

fn check_ai(cur: &mut Cursor<'_>, base: &BattleState, rules: BattleRules<'_>) {
    let mut action = [0u8; 256];
    action[1] = 1;
    action[218] = cur.byte() % (AI_CLASSES + 1);
    let mut correct = [0u8; 2_048];
    for byte in &mut correct[..16] {
        *byte = cur.byte();
    }
    let mut intel = [1u8; 2_560];
    for byte in &mut intel[..100] {
        *byte = u8::from(!cur.byte().is_multiple_of(4));
    }
    let mut pattern = [0xFFu8; 240 * AI_CLASSES as usize];
    let filled = (usize::from(cur.byte()) * 6).min(pattern.len());
    for rule in pattern[..filled].as_chunks_mut::<6>().0 {
        let condition = u16::from(cur.byte() % 20);
        rule[..2].copy_from_slice(&condition.to_le_bytes());
        rule[2..4].copy_from_slice(&cur.half().to_le_bytes());
        rule[4..].copy_from_slice(&cur.half().to_le_bytes());
    }
    let tables = AiTables::parse(
        &action,
        &correct,
        &intel,
        &pattern,
        &[0u8; 1_280],
        &[0u8; 768],
        &[0u8; 32],
    );
    let Ok(ai) = tables else {
        return;
    };
    let rules = rules.with_ai(ai);
    let mut candidates = [(0, 4), (1, 4), (218, 0)].map(|(tokugi_id, target)| AiCandidate {
        tokugi_id,
        target,
        score: 0,
    });
    let mut prng = base.prng;
    let selection = select_ai_action(&ai, &rules, base, 0, &mut candidates, &mut prng);
    if let Some(best) = selection.action {
        assert!(candidates.iter().all(|c| c.score <= best.score));
    }
}

fuzz_target!(|data: &[u8]| {
    let mut cur = Cursor { data, pos: 0 };
    let base = build_state(&mut cur);
    let count = usize::from(cur.byte()) % (MAX_PLAN + 1);
    let plan: Vec<SlotAction> = (0..count).map(|idx| decode_action(&mut cur, idx)).collect();
    let (dmg_raw, mut tok_raw, ditem_raw, item_raw) = build_synthetic_catalog();
    mutate_spell(&mut cur, &mut tok_raw);
    let (Ok(dmg), Ok(tok), Ok(ditem), Ok(items)) = (
        DamageTable::parse(&dmg_raw),
        TokugiTable::parse(&tok_raw),
        DamageItemTable::parse(&ditem_raw),
        ItemTable::parse(&item_raw),
    ) else {
        return;
    };
    let rules = BattleRules::new(dmg, tok).with_items(ditem, items);
    check_turn(&base, &plan, &rules);
    check_validated_turn(&base, &plan, &rules);
    check_scouting(&base, cur.half(), &rules);
    check_ai(&mut cur, &base, rules);
});
