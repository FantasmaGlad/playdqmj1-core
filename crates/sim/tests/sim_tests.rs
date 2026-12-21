use playdqmj1_formats::tables::growth::DamageTable;
use playdqmj1_formats::tables::skill::TokugiTable;
use playdqmj1_sim::{
    ActionKind, ActionOutcome, AnsiLcg, BattleMode, BattlePrng, BattleRules, BattleState,
    Combatant, CombatantFlags, EventBuffer, PrngState, ResistanceOutcome, SimError, SlotAction,
    damage::{apply_resistance_and_guard, eval_critical_base, eval_physical_base, eval_spell_base},
    resolve_ordered_turn,
};

fn synthetic_tables() -> (Vec<u8>, Vec<u8>) {
    let mut dmg = vec![0u8; 256 * 8];
    dmg[0] = 0;
    dmg[8] = 2;
    dmg[218 * 8] = 1;
    dmg[220 * 8] = 177;

    let mut tok = vec![0u8; 256 * 40];
    let put_signed = |buf: &mut [u8], idx: usize, off: usize, v: i16| {
        buf[idx * 40 + off..idx * 40 + off + 2].copy_from_slice(&v.to_le_bytes());
    };
    let put_half = |buf: &mut [u8], idx: usize, off: usize, v: u16| {
        buf[idx * 40 + off..idx * 40 + off + 2].copy_from_slice(&v.to_le_bytes());
    };
    let put_word = |buf: &mut [u8], idx: usize, off: usize, v: u32| {
        buf[idx * 40 + off..idx * 40 + off + 4].copy_from_slice(&v.to_le_bytes());
    };

    put_word(&mut tok, 0, 28, 0x03B1_EF61);
    put_half(&mut tok, 0, 32, 9999);
    put_half(&mut tok, 0, 34, 0x0003);

    put_half(&mut tok, 1, 2, 2);
    put_signed(&mut tok, 1, 8, 7);
    put_signed(&mut tok, 1, 10, 12);
    put_signed(&mut tok, 1, 12, 12);
    put_signed(&mut tok, 1, 14, 99);
    put_signed(&mut tok, 1, 16, 50);
    put_signed(&mut tok, 1, 18, 499);
    put_signed(&mut tok, 1, 20, 2);
    tok[40 + 22] = 1;
    tok[40 + 23] = 5;
    tok[40 + 24] = 5;
    put_word(&mut tok, 1, 28, 0x0275_D842);
    put_half(&mut tok, 1, 32, 307);
    put_half(&mut tok, 1, 34, 0x0003);

    put_word(&mut tok, 218, 28, 0x0002_0810);
    put_half(&mut tok, 218, 32, 0xFFFF);
    (dmg, tok)
}

fn sample_unit(side: u8, hp: u16, atk: u16, def: u16, wis: u16) -> Combatant {
    Combatant {
        flags: CombatantFlags::new(CombatantFlags::ACTIVE),
        side,
        species_id: 1,
        level: 5,
        hp,
        max_hp: hp,
        mp: 20,
        max_mp: 20,
        attack: atk,
        defense: def,
        agility: 25,
        wisdom: wis,
        ..Combatant::default()
    }
}

#[test]
fn prng_sequences_match_arm9_recurrences() {
    let mut prng = PrngState::new(0x1357_2468, 0x9ABC_DEF1);
    let mut expected_counter: u32 = 0x1357_2468;
    let mut expected_value: u32 = 0x9ABC_DEF1;
    for _ in 0..256 {
        let got = prng.next_u32();
        let next = expected_value.wrapping_add(
            expected_counter
                .wrapping_add(expected_value >> 1)
                .wrapping_add(0x795B_3D1F),
        );
        expected_counter = expected_counter.wrapping_add(1);
        expected_value = next;
        assert_eq!(got, next);
    }

    let mut lcg = AnsiLcg::new(0x0000_BEEF);
    let mut s: u32 = 0x0000_BEEF;
    for _ in 0..256 {
        s = s.wrapping_mul(0x41C6_4E6D).wrapping_add(0x3039);
        let expected = u16::try_from((s >> 16) & 0x7FFF).unwrap_or(0);
        assert_eq!(lcg.next_u16(), expected);
    }
}

#[test]
fn parallel_instances_stay_bit_identical_and_isolated() -> Result<(), Box<dyn std::error::Error>> {
    let (dmg_bytes, tok_bytes) = synthetic_tables();
    let dmg = DamageTable::parse(&dmg_bytes)?;
    let tok = TokugiTable::parse(&tok_bytes)?;
    let rules = BattleRules::new(dmg, tok);

    let mut base = BattleState {
        mode: BattleMode::WifiSynced,
        turn: 0,
        player_side_bit: 0,
        enemy_side_bit: 4,
        prng: BattlePrng::new(PrngState::new(1, 2), PrngState::new(7, 0x1234_5678)),
        combatants: [Combatant::default(); 8],
    };
    base.combatants[0] = sample_unit(0, 120, 80, 40, 100);
    base.combatants[4] = sample_unit(1, 100, 60, 30, 60);

    let mut a = base;
    let mut b = base;
    let actions = [
        SlotAction {
            actor: 0,
            target: 4,
            kind: ActionKind::Attack,
            critical: false,
        },
        SlotAction {
            actor: 4,
            target: 0,
            kind: ActionKind::Skill(1),
            critical: false,
        },
    ];
    let mut ev_a = EventBuffer::new();
    let mut ev_b = EventBuffer::new();
    let sum_a = resolve_ordered_turn(&mut a, &actions, &rules, &mut ev_a)?;
    let sum_b = resolve_ordered_turn(&mut b, &actions, &rules, &mut ev_b)?;
    assert_eq!(sum_a, sum_b);
    assert_eq!(a, b);
    assert_eq!(ev_a, ev_b);
    assert!(a.combatants[4].hp < 100);
    assert!(a.combatants[0].hp < 120);
    Ok(())
}

#[test]
fn defend_halves_damage_and_resistance_tiers_apply() -> Result<(), Box<dyn std::error::Error>> {
    let (dmg_bytes, tok_bytes) = synthetic_tables();
    let dmg = DamageTable::parse(&dmg_bytes)?;
    let tok = TokugiTable::parse(&tok_bytes)?;
    let rules = BattleRules::new(dmg, tok);

    let mut unguarded = BattleState {
        mode: BattleMode::WifiSynced,
        prng: BattlePrng::new(PrngState::default(), PrngState::new(5, 0x5555_1234)),
        ..BattleState::default()
    };
    unguarded.combatants[0] = sample_unit(0, 100, 90, 20, 120);
    unguarded.combatants[4] = sample_unit(1, 100, 50, 20, 50);
    let mut guarded = unguarded;

    let mut ev1 = EventBuffer::new();
    let mut ev2 = EventBuffer::new();
    resolve_ordered_turn(
        &mut unguarded,
        &[
            SlotAction {
                actor: 4,
                target: 4,
                kind: ActionKind::PsycheUp,
                critical: false,
            },
            SlotAction {
                actor: 0,
                target: 4,
                kind: ActionKind::Attack,
                critical: false,
            },
        ],
        &rules,
        &mut ev1,
    )?;
    resolve_ordered_turn(
        &mut guarded,
        &[
            SlotAction {
                actor: 4,
                target: 4,
                kind: ActionKind::Defend,
                critical: false,
            },
            SlotAction {
                actor: 0,
                target: 4,
                kind: ActionKind::Attack,
                critical: false,
            },
        ],
        &rules,
        &mut ev2,
    )?;
    let d1 = 100 - unguarded.combatants[4].hp;
    let d2 = 100 - guarded.combatants[4].hp;
    assert_eq!(d2, d1 >> 1);
    assert!(!guarded.combatants[4].is_guarding());

    let mut absorb_state = BattleState {
        mode: BattleMode::WifiSynced,
        prng: BattlePrng::new(PrngState::default(), PrngState::new(9, 0x1111_2222)),
        ..BattleState::default()
    };
    absorb_state.combatants[0] = sample_unit(0, 100, 40, 20, 200);
    let mut target = sample_unit(1, 100, 40, 20, 20);
    target.hp = 50;
    target.resistances[1] = 7;
    absorb_state.combatants[4] = target;

    let mut ev3 = EventBuffer::new();
    resolve_ordered_turn(
        &mut absorb_state,
        &[SlotAction {
            actor: 0,
            target: 4,
            kind: ActionKind::Skill(1),
            critical: false,
        }],
        &rules,
        &mut ev3,
    )?;
    assert!(matches!(
        ev3.as_slice().first().map(|e| e.outcome),
        Some(ActionOutcome::Absorbed { amount }) if amount > 0
    ));
    assert!(absorb_state.combatants[4].hp > 50);
    Ok(())
}

#[test]
fn rejects_out_of_bounds_slots_and_low_mp_without_panicking()
-> Result<(), Box<dyn std::error::Error>> {
    let (dmg_bytes, tok_bytes) = synthetic_tables();
    let dmg = DamageTable::parse(&dmg_bytes)?;
    let tok = TokugiTable::parse(&tok_bytes)?;
    let rules = BattleRules::new(dmg, tok);
    let mut state = BattleState::default();
    state.combatants[0] = sample_unit(0, 50, 30, 10, 30);
    state.combatants[0].mp = 1;
    state.combatants[4] = sample_unit(1, 50, 30, 10, 30);
    let mut ev = EventBuffer::new();

    let bad_slot = resolve_ordered_turn(
        &mut state,
        &[SlotAction {
            actor: 9,
            target: 4,
            kind: ActionKind::Attack,
            critical: false,
        }],
        &rules,
        &mut ev,
    );
    assert_eq!(bad_slot, Err(SimError::InvalidSlot { slot: 9 }));

    let low_mp = resolve_ordered_turn(
        &mut state,
        &[SlotAction {
            actor: 0,
            target: 4,
            kind: ActionKind::Skill(1),
            critical: false,
        }],
        &rules,
        &mut ev,
    );
    assert_eq!(
        low_mp,
        Err(SimError::InsufficientMp {
            slot: 0,
            required: 2,
            available: 1,
        })
    );
    Ok(())
}

#[test]
fn overlay1_formula_vectors_match_arm9_unicorn_oracle() -> Result<(), Box<dyn std::error::Error>> {
    let (dmg_bytes, tok_bytes) = synthetic_tables();
    let dmg = DamageTable::parse(&dmg_bytes)?;
    let tok = TokugiTable::parse(&tok_bytes)?;
    let rules = BattleRules::new(dmg, tok);
    let attack = rules.tokugi_profile(0)?;
    let frizz = rules.tokugi_profile(1)?;

    let phys_cases = [
        (10u16, 40u16, 0u8, 0i16, 8u32, 0x94A9_BEDA_u32),
        (30, 50, 0, 3, 9, 0x5859_DB6E),
        (22, 10, 0, 9, 9, 0x5859_DB6E),
        (80, 40, 0, 32, 9, 0x5859_DB6E),
        (80, 40, 2, 100, 9, 0x5859_DB6E),
        (200, 30, 4, 683, 9, 0x5859_DB6E),
    ];
    for (atk, def, tension, expected, exp_cnt, exp_val) in phys_cases {
        let mut a = sample_unit(0, 100, atk, def, 120);
        a.tension_stage = tension;
        let d = sample_unit(1, 100, atk, def, 120);
        let mut prng = BattlePrng::new(
            PrngState::new(7, 0x1234_5678),
            PrngState::new(7, 0x1234_5678),
        );
        let got = eval_physical_base(&a, &d, &attack, BattleMode::WifiSynced, 0, &mut prng);
        assert_eq!(
            (got, prng.synced.counter, prng.synced.value),
            (expected, exp_cnt, exp_val)
        );
    }

    let crit_cases = [
        (22u16, 20i16, 9u32, 0x5859_DB6E_u32),
        (80, 76, 10, 0xFDE2_064D),
        (350, 332, 10, 0xFDE2_064D),
    ];
    for (atk, expected, exp_cnt, exp_val) in crit_cases {
        let a = sample_unit(0, 100, atk, 40, 120);
        let d = sample_unit(1, 100, atk, 40, 120);
        let mut prng = BattlePrng::new(
            PrngState::new(7, 0x1234_5678),
            PrngState::new(7, 0x1234_5678),
        );
        let got = eval_critical_base(&a, &d, &attack, BattleMode::WifiSynced, 0, 4, &mut prng);
        assert_eq!(
            (got, prng.synced.counter, prng.synced.value),
            (expected, exp_cnt, exp_val)
        );
    }

    let expected_frizz = [
        ResistanceOutcome::Damage(34),
        ResistanceOutcome::Damage(23),
        ResistanceOutcome::Damage(17),
        ResistanceOutcome::Damage(11),
        ResistanceOutcome::Damage(5),
        ResistanceOutcome::Immune,
        ResistanceOutcome::Bounced(23),
        ResistanceOutcome::Absorbed(23),
    ];
    for (tier, exp) in expected_frizz.iter().enumerate() {
        let a = sample_unit(0, 100, 80, 40, 120);
        let mut d = sample_unit(1, 100, 80, 40, 120);
        d.resistances = [u8::try_from(tier).unwrap_or(1); 20];
        let mut prng = BattlePrng::new(
            PrngState::new(7, 0x1234_5678),
            PrngState::new(7, 0x1234_5678),
        );
        let raw = eval_spell_base(&a, &d, &frizz, BattleMode::WifiSynced, 0, 4, &mut prng);
        assert_eq!(raw, 23);
        let outcome = apply_resistance_and_guard(raw, &d, &frizz, BattleMode::WifiSynced, 4, 0);
        assert_eq!(outcome, *exp);
    }
    Ok(())
}
