use playdqmj1_formats::tables::ai::{AI_RULE_TERMINATOR, AI_SCORE_VETO, AiTables};
use playdqmj1_formats::tables::growth::{DamageItemTable, DamageTable};
use playdqmj1_formats::tables::item::ItemTable;
use playdqmj1_formats::tables::skill::TokugiTable;
use playdqmj1_sim::{
    ActionKind, ActionOutcome, AiCandidate, BattleMode, BattlePrng, BattleRules, BattleState,
    Combatant, CombatantFlags, EventBuffer, InitiativeEntry, PrngState, SCOUT_MAX_BP, SlotAction,
    StatKind, StatusFlags, apply_scout_curve, apply_status, compute_initiative_score,
    eval_item_heal, eval_scout_contribution_bp, resolve_action, resolve_ordered_turn,
    resolve_scout_attempt, roll_scout_success, score_ai_candidate, select_ai_action,
    sort_turn_order, tick_end_of_turn,
};

fn build_tables() -> (Vec<u8>, Vec<u8>, Vec<u8>, Vec<u8>) {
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
    tok[218 * 40 + 28..218 * 40 + 32].copy_from_slice(&0x0002_0810u32.to_le_bytes());
    tok[220 * 40 + 28..220 * 40 + 32].copy_from_slice(&0x0002_0800u32.to_le_bytes());

    let mut ditem = vec![0u8; 16 * 8];
    ditem[0] = 191;
    ditem[8] = 197;
    ditem[16] = 201;

    let mut items = vec![0u8; 8 + 16 * 92];
    items[0..4].copy_from_slice(b"ITEM");
    items[4..8].copy_from_slice(&16u32.to_le_bytes());
    items[8 + 5] = 30;
    items[8 + 6] = 40;
    items[8 + 92 + 5] = 10;
    items[8 + 92 + 6] = 10;
    items[8 + 184 + 5] = 15;
    items[8 + 184 + 6] = 25;
    (dmg, tok, ditem, items)
}

fn unit(side: u8, hp: u16, atk: u16, def: u16, agi: u16) -> Combatant {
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

#[test]
fn initiative_priorities_and_overlay1_tie_break_sort() {
    let slow = unit(0, 50, 20, 10, 10);
    let fast = unit(1, 50, 20, 10, 90);
    let mut prng = BattlePrng::new(
        PrngState::new(7, 0x1234_5678),
        PrngState::new(7, 0x1234_5678),
    );
    let s_def = compute_initiative_score(0, &slow, 218, 0, &mut prng, true);
    let s_atk = compute_initiative_score(4, &fast, 0, 0, &mut prng, true);
    let s_c1 = compute_initiative_score(1, &slow, 0xC1, 0, &mut prng, true);
    let s_max = compute_initiative_score(2, &slow, 0xF6, 0, &mut prng, true);
    assert!(s_def > s_atk);
    assert!(s_c1 > s_def);
    assert!(s_max > s_c1);

    let mut entries = [
        InitiativeEntry {
            slot: 0,
            tokugi_id: 0,
            score: 50,
        },
        InitiativeEntry {
            slot: 4,
            tokugi_id: 0,
            score: 50,
        },
        InitiativeEntry {
            slot: 1,
            tokugi_id: 218,
            score: 4010,
        },
    ];
    let draws_before = prng.draws;
    sort_turn_order(&mut entries, &mut prng, true);
    assert_eq!(entries[0].slot, 1);
    assert!(prng.draws > draws_before);
}

#[test]
fn statuses_and_psyche_up_in_ordered_turn() -> Result<(), String> {
    let (dmg_r, tok_r, ditem_r, item_r) = build_tables();
    let rules = BattleRules::new(
        DamageTable::parse(&dmg_r).map_err(|e| format!("{e}"))?,
        TokugiTable::parse(&tok_r).map_err(|e| format!("{e}"))?,
    )
    .with_items(
        DamageItemTable::parse(&ditem_r).map_err(|e| format!("{e}"))?,
        ItemTable::parse(&item_r).map_err(|e| format!("{e}"))?,
    );

    let mut state = BattleState {
        mode: BattleMode::WifiSynced,
        prng: BattlePrng::new(PrngState::default(), PrngState::new(11, 0xBEEF_1234)),
        ..BattleState::default()
    };
    state.combatants[0] = unit(0, 100, 40, 20, 30);
    state.combatants[0].hp = 40;
    state.combatants[0].mp = 5;
    apply_status(&mut state.combatants[0], StatusFlags::POISON, 3);
    state.combatants[4] = unit(1, 100, 30, 20, 20);
    apply_status(&mut state.combatants[4], StatusFlags::STUN, 1);

    let mut ev = EventBuffer::new();
    let _ = resolve_ordered_turn(
        &mut state,
        &[
            SlotAction {
                actor: 0,
                target: 0,
                kind: ActionKind::PsycheUp,
                critical: false,
            },
            SlotAction {
                actor: 4,
                target: 0,
                kind: ActionKind::Attack,
                critical: false,
            },
        ],
        &rules,
        &mut ev,
    )
    .map_err(|e| format!("{e}"))?;
    assert_eq!(state.combatants[0].tension_stage, 1);
    assert!(
        ev.as_slice()
            .iter()
            .any(|e| e.outcome == ActionOutcome::StatusBlocked)
    );
    assert!(
        ev.as_slice()
            .iter()
            .any(|e| matches!(e.outcome, ActionOutcome::PoisonTick { amount: 6 }))
    );
    assert_eq!(state.combatants[0].hp, 34);
    assert!(!state.combatants[4].status.contains(StatusFlags::STUN));
    Ok(())
}

#[test]
fn items_and_stat_stages_work_deterministically() -> Result<(), String> {
    let (dmg_r, tok_r, ditem_r, item_r) = build_tables();
    let rules = BattleRules::new(
        DamageTable::parse(&dmg_r).map_err(|e| format!("{e}"))?,
        TokugiTable::parse(&tok_r).map_err(|e| format!("{e}"))?,
    )
    .with_items(
        DamageItemTable::parse(&ditem_r).map_err(|e| format!("{e}"))?,
        ItemTable::parse(&item_r).map_err(|e| format!("{e}"))?,
    );

    let mut state = BattleState {
        mode: BattleMode::WifiSynced,
        prng: BattlePrng::new(PrngState::default(), PrngState::new(11, 0xBEEF_1234)),
        ..BattleState::default()
    };
    state.combatants[0] = unit(0, 100, 40, 20, 30);
    state.combatants[0].hp = 34;
    apply_status(&mut state.combatants[0], StatusFlags::POISON, 3);
    let mut ev = EventBuffer::new();

    resolve_action(
        &mut state,
        SlotAction {
            actor: 0,
            target: 0,
            kind: ActionKind::Item(0),
            critical: false,
        },
        &rules,
        &mut ev,
    )
    .map_err(|e| format!("{e}"))?;
    assert!(state.combatants[0].hp >= 64 && state.combatants[0].hp <= 74);

    resolve_action(
        &mut state,
        SlotAction {
            actor: 0,
            target: 0,
            kind: ActionKind::Item(1),
            critical: false,
        },
        &rules,
        &mut ev,
    )
    .map_err(|e| format!("{e}"))?;
    assert!(!state.combatants[0].status.contains(StatusFlags::POISON));

    resolve_action(
        &mut state,
        SlotAction {
            actor: 0,
            target: 0,
            kind: ActionKind::Skill(41),
            critical: false,
        },
        &rules,
        &mut ev,
    )
    .map_err(|e| format!("{e}"))?;
    assert_eq!(state.combatants[0].stat_stages.attack, 2);
    assert_eq!(state.combatants[0].effective_attack(), 60);
    assert!(ev.as_slice().iter().any(|e| matches!(
        e.outcome,
        ActionOutcome::StatChanged {
            stat: StatKind::Attack,
            stage: 2
        }
    )));

    let mut prng = BattlePrng::new(PrngState::default(), PrngState::new(7, 0x1234_5678));
    let fixed = eval_item_heal(30, 30, &mut prng, true);
    assert_eq!(fixed, 30);
    assert_eq!(prng.synced, PrngState::new(8, 0x94A9_BEDA));
    let h = eval_item_heal(30, 40, &mut prng, true);
    assert!((30..=40).contains(&h));
    tick_end_of_turn(&mut state, &mut ev).map_err(|e| format!("{e}"))?;
    Ok(())
}

#[test]
fn scouting_curve_contribution_and_roll_match_overlay1() -> Result<(), String> {
    assert_eq!(apply_scout_curve(1_500), 1_500);
    assert_eq!(apply_scout_curve(2_500), 2_400);
    assert_eq!(apply_scout_curve(3_883), 3_329);
    assert_eq!(apply_scout_curve(4_500), 3_600);
    assert_eq!(apply_scout_curve(6_000), 4_000);

    let mole = unit(0, 29, 16, 8, 11);
    let mut slime = unit(1, 8, 8, 5, 10);
    slime.hp = 6;
    slime.initial_hp = 6;
    slime.scout_rate = 100;
    assert_eq!(eval_scout_contribution_bp(7, &mole, &slime, 0), 3_595);
    assert_eq!(eval_scout_contribution_bp(7, &mole, &slime, 1), 1_797);

    let mut immune = slime;
    immune.scout_rate = 0;
    assert_eq!(eval_scout_contribution_bp(7, &mole, &immune, 0), 0);
    let mut guaranteed = slime;
    guaranteed.scout_rate = u8::MAX;
    assert_eq!(
        eval_scout_contribution_bp(7, &mole, &guaranteed, 0),
        SCOUT_MAX_BP
    );
    let mut strong = slime;
    strong.attack = 40;
    assert_eq!(eval_scout_contribution_bp(7, &mole, &strong, 0), 0);

    let mut prng = BattlePrng::new(
        PrngState::new(0x4383, 0xDAD2_ADC5),
        PrngState::new(7, 0x1234_5678),
    );
    let rolled = roll_scout_success(3_595, &mut prng, false);
    assert_eq!(rolled.rounded_bp, 3_595);
    assert_eq!(rolled.roll, 2_745);
    assert!(rolled.succeeded);
    let high = roll_scout_success(9_901, &mut prng, true);
    assert_eq!(high.rounded_bp, SCOUT_MAX_BP);
    assert!(high.succeeded);

    let (dmg_r, tok_r, _, _) = build_tables();
    let rules = BattleRules::new(
        DamageTable::parse(&dmg_r).map_err(|e| format!("{e}"))?,
        TokugiTable::parse(&tok_r).map_err(|e| format!("{e}"))?,
    );
    let mut state = BattleState {
        mode: BattleMode::Solo,
        prng: BattlePrng::new(PrngState::new(0x4302, 0xED2B_2EA5), PrngState::default()),
        ..BattleState::default()
    };
    state.combatants[0] = mole;
    state.combatants[4] = slime;
    let mut ev = EventBuffer::new();
    let res = resolve_scout_attempt(&mut state, &[0], 4, 0, &rules, &mut ev)
        .map_err(|e| format!("{e}"))?;
    assert!(res.raw_bp > 3_000 && res.raw_bp <= 4_500);
    assert_eq!(ev.as_slice().len(), 1);
    Ok(())
}

#[test]
fn multi_table_ai_scores_intel_gates_and_vetoes() -> Result<(), String> {
    let (dmg_r, tok_r, _, _) = build_tables();
    let rules = BattleRules::new(
        DamageTable::parse(&dmg_r).map_err(|e| format!("{e}"))?,
        TokugiTable::parse(&tok_r).map_err(|e| format!("{e}"))?,
    );
    let mut action = [0u8; 256];
    action[0] = 0;
    action[218] = 1;
    let mut correct = [0u8; 2_048];
    correct[0..2].copy_from_slice(&100i16.to_le_bytes());
    correct[218 * 8..218 * 8 + 2].copy_from_slice(&50i16.to_le_bytes());
    let mut intel = [0u8; 2_560];
    intel[5 * 5 + 2] = 1;
    let mut pattern = [0xFFu8; 480];
    pattern[0..2].copy_from_slice(&5u16.to_le_bytes());
    pattern[2..4].copy_from_slice(&AI_SCORE_VETO.to_le_bytes());
    pattern[4..6].copy_from_slice(&20i16.to_le_bytes());
    pattern[6..8].copy_from_slice(&AI_RULE_TERMINATOR.to_le_bytes());
    pattern[240..242].copy_from_slice(&AI_RULE_TERMINATOR.to_le_bytes());

    let ai = AiTables::parse(
        &action,
        &correct,
        &intel,
        &pattern,
        &[0u8; 1_280],
        &[0u8; 768],
        &[0u8; 32],
    )
    .map_err(|e| format!("{e}"))?;

    let mut state = BattleState {
        mode: BattleMode::WifiSynced,
        prng: BattlePrng::new(PrngState::default(), PrngState::new(3, 0x1234_5678)),
        ..BattleState::default()
    };
    state.combatants[0] = unit(0, 50, 20, 10, 15);
    state.combatants[0].ai_intel = 2;
    state.combatants[4] = unit(1, 50, 20, 10, 15);
    state.combatants[4]
        .flags
        .set(CombatantFlags::GUARDING, true);

    let mut cands = [
        AiCandidate {
            tokugi_id: 0,
            target: 4,
            score: 0,
        },
        AiCandidate {
            tokugi_id: 218,
            target: 0,
            score: 0,
        },
    ];
    let mut prng = state.prng;
    let picked = select_ai_action(&ai, &rules, &state, 0, &mut cands, &mut prng);
    assert_eq!(picked.map(|c| c.tokugi_id), Some(218));
    assert_eq!(cands[0].score, AI_SCORE_VETO);

    state.combatants[0].ai_intel = 0;
    let picked_low_intel = select_ai_action(&ai, &rules, &state, 0, &mut cands, &mut prng);
    assert_eq!(picked_low_intel.map(|c| c.tokugi_id), Some(0));
    Ok(())
}

#[test]
fn ai_hp_ratio_conditions_do_not_overflow_u16() -> Result<(), String> {
    let (dmg_r, tok_r, _, _) = build_tables();
    let rules = BattleRules::new(
        DamageTable::parse(&dmg_r).map_err(|e| format!("{e}"))?,
        TokugiTable::parse(&tok_r).map_err(|e| format!("{e}"))?,
    );
    let action = [0u8; 256];
    let correct = [0u8; 2_048];
    let intel = [1u8; 2_560];
    let mut pattern = [0xFFu8; 240];
    let conds = [(1u16, 10i16), (2u16, 20i16), (3u16, 40i16), (4u16, 80i16)];
    for (idx, (cid, bonus)) in conds.into_iter().enumerate() {
        let off = idx * 6;
        pattern[off..off + 2].copy_from_slice(&cid.to_le_bytes());
        pattern[off + 2..off + 4].copy_from_slice(&bonus.to_le_bytes());
        pattern[off + 4..off + 6].copy_from_slice(&0i16.to_le_bytes());
    }
    pattern[24..26].copy_from_slice(&AI_RULE_TERMINATOR.to_le_bytes());

    let ai = AiTables::parse(
        &action,
        &correct,
        &intel,
        &pattern,
        &[0u8; 1_280],
        &[0u8; 768],
        &[0u8; 32],
    )
    .map_err(|e| format!("{e}"))?;

    let mut state = BattleState::default();
    state.combatants[0] = unit(0, 60_000, 20, 10, 15);
    state.combatants[0].hp = 40_000;
    state.combatants[4] = unit(1, 60_000, 20, 10, 15);
    state.combatants[4].hp = 40_000;
    assert_eq!(score_ai_candidate(&ai, &rules, &state, 0, 4, 0), 0);

    state.combatants[0].hp = 20_000;
    state.combatants[0].max_hp = 50_000;
    state.combatants[4].hp = 20_000;
    state.combatants[4].max_hp = 50_000;
    assert_eq!(score_ai_candidate(&ai, &rules, &state, 0, 4, 0), 50);
    Ok(())
}
