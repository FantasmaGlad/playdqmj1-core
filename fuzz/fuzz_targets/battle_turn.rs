#![no_main]

use libfuzzer_sys::fuzz_target;
use playdqmj1_core::formats::tables::ai::AiTables;
use playdqmj1_core::formats::tables::growth::{DamageItemTable, DamageTable};
use playdqmj1_core::formats::tables::item::ItemTable;
use playdqmj1_core::formats::tables::skill::TokugiTable;
use playdqmj1_core::proto::MAX_STAT_VALUE;
use playdqmj1_core::sim::{
    ActionKind, AiMind, BattleLog, BattleMode, BattleOrder, BattlePrng, BattleRules, BattleState,
    FighterSpec, FoeScript, Inventory, ItemStack, LogEvent, MAX_LOG_EVENTS, MAX_SLOTS, PrngState,
    ScoutTarget, SimError, SkillList, TeamSpec, Traits, TurnMinds, choose_skill,
    resolve_scout_attempt, resolve_turn, resolve_turn_with_minds, score_skill, validate_order,
    validate_orders,
};

const MODES: [BattleMode; 5] = [
    BattleMode::Solo,
    BattleMode::Arena,
    BattleMode::WifiA,
    BattleMode::WifiB,
    BattleMode::WifiSynced,
];
const MAX_TURNS: u8 = 12;
const MAX_PLAN: u8 = 9;
const SKILL_FORMULAS: u8 = 208;
const ITEM_FORMULAS: [u8; 20] = [
    39, 41, 67, 78, 191, 192, 193, 194, 195, 196, 197, 198, 199, 200, 201, 202, 203, 204, 205, 250,
];
const ITEM_ROWS: usize = 32;
const AI_CLASSES: u8 = 2;
const IDLE_MIND: [u8; 2_560] = [0; 2_560];
const AIM_ROUTINES: u32 = 149;
const LOG_CEILING: usize = MAX_LOG_EVENTS / 2;

struct Cursor<'a> {
    data: &'a [u8],
    pos: usize,
    state: u32,
}

impl Cursor<'_> {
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

    fn noise(&mut self) -> u32 {
        self.state ^= self.state << 13;
        self.state ^= self.state >> 17;
        self.state ^= self.state << 5;
        self.state
    }

    fn below(&mut self, bound: u32) -> u8 {
        (self.noise() % bound.min(256)).to_le_bytes()[0]
    }

    fn sparse(&mut self) -> u32 {
        match self.noise() % 4 {
            0 => u32::MAX,
            1 => self.noise() & self.noise(),
            _ => self.noise() | self.noise(),
        }
    }
}

struct Catalog {
    damage: Vec<u8>,
    tokugi: Vec<u8>,
    damage_items: Vec<u8>,
    items: Vec<u8>,
    aims: Vec<u8>,
}

impl Catalog {
    fn new(cur: &mut Cursor<'_>) -> Self {
        let mut damage = vec![0u8; 256 * 8];
        let mut tokugi = vec![0u8; 256 * 40];
        for (id, record) in (0..=u8::MAX).zip(damage.as_chunks_mut::<8>().0) {
            record[0] = match id {
                0 => 0,
                182 => 170,
                183 => 171,
                218 => 1,
                219 => 176,
                220 => 177,
                222 => 179,
                233 | 234 => 0,
                235 => 180,
                244 => 189,
                245 => 190,
                _ => id % SKILL_FORMULAS,
            };
            record[4] = cur.below(4);
        }
        for record in tokugi.as_chunks_mut::<40>().0 {
            fill_skill(cur, record);
        }
        let mut damage_items = vec![0u8; ITEM_ROWS * 8];
        let mut items = vec![0u8; 8 + ITEM_ROWS * 92];
        items[..4].copy_from_slice(b"ITEM");
        items[4..8].copy_from_slice(&32u32.to_le_bytes());
        for (index, record) in damage_items.as_chunks_mut::<8>().0.iter_mut().enumerate() {
            record[0] = ITEM_FORMULAS[index % ITEM_FORMULAS.len()];
            record[4] = cur.below(4);
        }
        for record in items[8..].as_chunks_mut::<92>().0 {
            record[1] = cur.below(101);
            record[5] = cur.below(256);
            record[6] = cur.below(256);
        }
        Self {
            damage,
            tokugi,
            damage_items,
            items,
            aims: (0..1_280).map(|_| cur.below(AIM_ROUTINES)).collect(),
        }
    }

    fn rules(&self) -> Option<BattleRules<'_>> {
        let minds = AiTables::parse(
            &IDLE_MIND[..256],
            &IDLE_MIND[..2_048],
            &IDLE_MIND,
            &IDLE_MIND[..240],
            &self.aims,
            &self.aims[..768],
            &IDLE_MIND[..32],
        );
        Some(
            BattleRules::new(
                DamageTable::parse(&self.damage).ok()?,
                TokugiTable::parse(&self.tokugi).ok()?,
                &minds.ok()?,
            )
            .ok()?
            .with_items(
                DamageItemTable::parse(&self.damage_items).ok()?,
                ItemTable::parse(&self.items).ok()?,
            ),
        )
    }
}

fn fill_skill(cur: &mut Cursor<'_>, record: &mut [u8]) {
    for byte in &mut record[8..22] {
        *byte = cur.below(256);
    }
    let cost = i16::from(cur.below(24)) - 2;
    record[2..4].copy_from_slice(&cost.to_le_bytes());
    record[5] = cur.below(4);
    record[6] = cur.below(2);
    record[22] = cur.below(32);
    record[23] = cur.below(14);
    record[24] = cur.below(14);
    record[25] = cur.below(4);
    record[28..32].copy_from_slice(&cur.sparse().to_le_bytes());
    record[32..34].copy_from_slice(&cur.noise().to_le_bytes()[..2]);
    record[34] = cur.below(4);
    record[36..40].copy_from_slice(&cur.sparse().to_le_bytes());
}

fn build_fighter(cur: &mut Cursor<'_>) -> FighterSpec {
    let wild = cur.byte().is_multiple_of(32);
    let mut bounded = |limit: u16| {
        let value = cur.half();
        if wild { value } else { value % (limit + 1) }
    };
    let (max_hp, max_mp) = (bounded(999).max(1), bounded(999));
    let [attack, defense, agility, wisdom] = [999; 4].map(&mut bounded);
    let mut ids: Vec<u8> = (0..cur.byte() % 34).map(|_| cur.below(256)).collect();
    ids.sort_unstable();
    ids.dedup();
    ids.retain(|&id| id != 0);
    FighterSpec {
        species_id: cur.half(),
        family: cur.below(10),
        level: cur.byte() % 101,
        max_hp,
        max_mp,
        attack,
        defense,
        agility,
        wisdom,
        resistances: core::array::from_fn(|_| cur.below(8)),
        traits: Traits::from_bits(cur.word() & cur.word() & Traits::KNOWN).unwrap_or_default(),
        weapon: cur.byte() % 145,
        skills: SkillList::new(&ids).unwrap_or_default(),
    }
}

fn build_items(cur: &mut Cursor<'_>) -> Inventory {
    let stacks: Vec<ItemStack> = (0u8..8)
        .map(|index| ItemStack {
            item_id: index * 4 + cur.below(4),
            count: 1 + cur.below(9),
        })
        .collect();
    Inventory::new(&stacks).unwrap_or_default()
}

fn build_battle(cur: &mut Cursor<'_>) -> Result<BattleState, SimError> {
    let mode = MODES[usize::from(cur.byte()) % MODES.len()];
    let prng = BattlePrng::new(
        PrngState::new(cur.word(), cur.word()),
        PrngState::new(cur.word(), cur.word()),
    );
    let sizes = cur.byte();
    let mut team = |size: u8| -> Vec<FighterSpec> {
        (0..(size & 7).min(4)).map(|_| build_fighter(cur)).collect()
    };
    let teams = [team(sizes ^ 3), team((sizes >> 4) ^ 3)];
    let stocks = [build_items(cur), build_items(cur)];
    let side = |index: usize| TeamSpec {
        fighters: &teams[index],
        items: stocks[index],
    };
    let mut state = BattleState::start(mode, prng, [side(0), side(1)])?;
    for slot in 0..8 {
        let script = FoeScript {
            actions: core::array::from_fn(|_| cur.below(8) * 7),
            pattern: cur.below(8),
            instinct: cur.below(4),
        };
        let _ = state.set_script(slot, script);
    }
    Ok(state)
}

fn build_order(cur: &mut Cursor<'_>, state: &BattleState, actor: u8) -> BattleOrder {
    let pick = cur.byte();
    let kind = match cur.byte() % 16 {
        0 => ActionKind::Attack,
        1 => ActionKind::Defend,
        2 => ActionKind::PsycheUp,
        3 => ActionKind::Skill(pick),
        _ if actor % 4 == 3 => ActionKind::Item(
            state
                .inventory(actor / 4)
                .map(Inventory::as_slice)
                .and_then(|stacks| stacks.get(usize::from(pick % 8)))
                .map_or(pick, |stack| stack.item_id),
        ),
        _ => ActionKind::Skill(
            (0..=u8::MAX)
                .map(|offset| pick.wrapping_add(offset))
                .find(|&id| knows(state, actor, id))
                .unwrap_or(pick),
        ),
    };
    BattleOrder {
        actor,
        target: cur.byte() % 9,
        kind,
    }
}

fn knows(state: &BattleState, actor: u8, id: u8) -> bool {
    state.learned_skill(actor) == Some(id) || id % 7 == actor % 7
}

fn check_views(state: &BattleState) {
    for slot in 0..=u8::MAX {
        let Some(view) = state.monster_view(slot) else {
            continue;
        };
        assert!(view.hp <= view.max_hp && view.mp <= view.max_mp);
        for value in [
            view.max_hp,
            view.max_mp,
            view.attack,
            view.defense,
            view.agility,
            view.wisdom,
        ] {
            assert!(value <= MAX_STAT_VALUE);
        }
        assert!(view.tension <= 4);
    }
}

const fn is_playable(verdict: Result<(), SimError>) -> bool {
    matches!(verdict, Ok(()) | Err(SimError::InsufficientMp { .. }))
}

fn check_plan(base: &BattleState, plan: &[BattleOrder], rules: &BattleRules<'_>) {
    let mut before = BattleLog::new();
    let _ = before.push(LogEvent::Left { target: 0 });
    let (mut first, mut second) = (*base, *base);
    let (mut told, mut retold) = (before.clone(), before.clone());
    let outcome = resolve_turn(&mut first, plan, rules, &mut told);
    assert_eq!(resolve_turn(&mut second, plan, rules, &mut retold), outcome);
    assert_eq!((first, &told), (second, &retold));
    let refused = plan
        .iter()
        .any(|order| !is_playable(validate_order(base, order, rules)));
    match outcome {
        Ok(summary) => {
            assert!(!refused);
            assert_eq!(summary.digest, first.state_digest());
            let drawn = first.generator().counter;
            assert_eq!(summary.draws, drawn.wrapping_sub(base.generator().counter));
        }
        Err(_) => {
            assert_eq!(first, *base);
            assert_eq!(told, BattleLog::new());
        }
    }
}

fn check_sides(state: &BattleState, plan: &[BattleOrder], rules: &BattleRules<'_>) {
    for side in 0..2 {
        let own: Vec<BattleOrder> = plan
            .iter()
            .copied()
            .filter(|order| order.actor / 4 == side)
            .collect();
        let complete = (0..3)
            .map(|index| side * 4 + index)
            .filter(|&slot| state.foe_view(slot).is_some_and(|view| view.alive))
            .all(|slot| own.iter().any(|order| order.actor == slot));
        let mut slots: Vec<u8> = own.iter().map(|order| order.actor).collect();
        slots.sort_unstable();
        slots.dedup();
        let sound = own
            .iter()
            .all(|order| validate_order(state, order, rules).is_ok());
        let accepted = validate_orders(state, side, &own, rules).is_ok();
        assert_eq!(accepted, complete && sound && slots.len() == own.len());
        if own.len() != plan.len() {
            assert!(validate_orders(state, side, plan, rules).is_err());
        }
    }
}

fn play_turn(cur: &mut Cursor<'_>, state: &mut BattleState, rules: &BattleRules<'_>) {
    let count = cur.byte() % (MAX_PLAN + 1);
    let plan: Vec<BattleOrder> = (0..count)
        .map(|index| build_order(cur, state, index))
        .collect();
    check_plan(state, &plan, rules);
    check_sides(state, &plan, rules);
    let mut acting = [false; MAX_SLOTS];
    let mut valid = Vec::with_capacity(plan.len());
    for order in plan {
        let verdict = validate_order(state, &order, rules);
        if !rules.supports(order.kind) {
            assert!(verdict.is_err());
        }
        if is_playable(verdict) && !core::mem::replace(&mut acting[usize::from(order.actor)], true)
        {
            valid.push(order);
        }
    }
    for slot in 0u8..8 {
        if state.foe_view(slot).is_some_and(|view| view.alive) && !acting[usize::from(slot)] {
            let defend = (0u8..8).map(|target| BattleOrder {
                actor: slot,
                target,
                kind: ActionKind::Defend,
            });
            let playable = |order: &BattleOrder| is_playable(validate_order(state, order, rules));
            valid.extend(defend.filter(playable).take(1));
        }
    }
    let mut log = BattleLog::new();
    let resolved = resolve_turn(state, &valid, rules, &mut log);
    assert!(resolved.is_ok(), "{resolved:?}");
    assert!(log.as_slice().len() <= LOG_CEILING);
}

fn check_scouting(cur: &mut Cursor<'_>, base: &BattleState, rules: &BattleRules<'_>) {
    let mut state = *base;
    let mut log = BattleLog::new();
    let party = [cur.byte() % 9, cur.byte() % 9, cur.byte() % 9];
    let target = ScoutTarget {
        slot: cur.byte() % 9,
        rate: cur.byte(),
        owned_count: cur.half(),
    };
    if resolve_scout_attempt(&mut state, &party, target, rules, &mut log).is_err() {
        assert_eq!(state, *base);
        assert_eq!(log, BattleLog::new());
    } else {
        assert_eq!(log.as_slice().len(), 1);
    }
}

fn check_thinkers(
    cur: &mut Cursor<'_>,
    base: &BattleState,
    tables: &AiTables<'_>,
    rules: &BattleRules<'_>,
) {
    let thinkers = TurnMinds {
        tables: *tables,
        minds: core::array::from_fn(|slot| {
            let tactic = cur.byte() % 5;
            let slot = u8::try_from(slot).unwrap_or(u8::MAX);
            let alive = base.foe_view(slot).is_some_and(|view| view.alive);
            alive.then_some(AiMind { tactic })
        }),
    };
    let (mut first, mut second) = (*base, *base);
    let (mut told, mut retold) = (BattleLog::new(), BattleLog::new());
    let outcome = resolve_turn_with_minds(&mut first, &[], &thinkers, rules, &mut told);
    let again = resolve_turn_with_minds(&mut second, &[], &thinkers, rules, &mut retold);
    assert_eq!((&outcome, first, &told), (&again, second, &retold));
    if outcome.is_err() {
        assert_eq!(first, *base);
        assert_eq!(told, BattleLog::new());
    }
}

fn check_minds(cur: &mut Cursor<'_>, base: &BattleState, rules: &BattleRules<'_>) {
    let action = [0u8; 256].map(|_| cur.below(u32::from(AI_CLASSES)));
    let correct = [0u8; 2_048].map(|_| cur.below(3));
    let intel = [0u8; 2_560].map(|_| cur.below(4));
    let mut pattern = [0xFFu8; 240 * AI_CLASSES as usize];
    let filled = (usize::from(cur.byte()) * 6).min(pattern.len());
    for rule in pattern[..filled].as_chunks_mut::<6>().0 {
        let condition = u16::try_from(cur.noise() % 320).unwrap_or(0);
        rule[..2].copy_from_slice(&condition.to_le_bytes());
        rule[2..].copy_from_slice(&cur.word().to_le_bytes());
    }
    let target = [0u8; 1_280];
    let tables = AiTables::parse(
        &action,
        &correct,
        &intel,
        &pattern,
        &target,
        &target[..768],
        &target[..32],
    );
    let Ok(tables) = tables else {
        return;
    };
    check_thinkers(cur, base, &tables, rules);
    for slot in 0..=8 {
        let mind = AiMind {
            tactic: cur.byte() % 5,
        };
        let mut state = *base;
        if score_skill(&mut state, slot, mind, cur.byte(), &tables, rules).is_err() {
            assert_eq!(state, *base);
        }
        let mut state = *base;
        match choose_skill(&mut state, slot, mind, &tables, rules) {
            Ok(choice) => {
                assert!(choice.score.is_none_or(|score| score >= 0));
                assert!(is_playable(validate_order(&state, &choice.order, rules)));
            }
            Err(_) => assert_eq!(state, *base),
        }
    }
}

fuzz_target!(|data: &[u8]| {
    let mut cur = Cursor {
        data,
        pos: 0,
        state: 1,
    };
    cur.state = cur.word() | 1;
    let catalog = Catalog::new(&mut cur);
    let Some(rules) = catalog.rules() else {
        return;
    };
    let Ok(mut state) = build_battle(&mut cur) else {
        return;
    };
    check_views(&state);
    for _ in 0..cur.byte() % (MAX_TURNS + 1) {
        if state.winner().is_some() {
            break;
        }
        play_turn(&mut cur, &mut state, &rules);
        check_views(&state);
    }
    check_scouting(&mut cur, &state, &rules);
    if state.winner().is_none() {
        check_minds(&mut cur, &state, &rules);
    }
});
