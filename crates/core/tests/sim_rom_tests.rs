use playdqmj1_core::formats::tables::ai::AiTables;
use playdqmj1_core::formats::tables::growth::{DamageItemTable, DamageTable};
use playdqmj1_core::formats::tables::item::ItemTable;
use playdqmj1_core::formats::tables::skill::TokugiTable;
use playdqmj1_core::nds::Rom;
use playdqmj1_core::sim::{
    ActionKind, ActionOutcome, AiCandidate, BattleMode, BattlePrng, BattleRules, BattleState,
    Combatant, CombatantFlags, EventBuffer, PrngState, SlotAction, end_turn,
    eval_scout_contribution_bp, resolve_action, resolve_ordered_turn, select_ai_action,
};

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

fn first_battle_state() -> BattleState {
    let mut state = BattleState {
        mode: BattleMode::Solo,
        player_side_bit: 0,
        enemy_side_bit: 4,
        ..BattleState::default()
    };
    state.combatants[0] = Combatant {
        flags: CombatantFlags::new(CombatantFlags::ACTIVE | CombatantFlags::WAKE_ON_DAMAGE),
        side: 0,
        species_id: 144,
        level: 1,
        hp: 29,
        max_hp: 29,
        mp: 12,
        max_mp: 12,
        attack: 16,
        defense: 8,
        agility: 11,
        wisdom: 8,
        ..Combatant::default()
    };
    state.combatants[4] = Combatant {
        flags: CombatantFlags::new(CombatantFlags::ACTIVE | CombatantFlags::WAKE_ON_DAMAGE),
        side: 1,
        species_id: 1,
        level: 1,
        hp: 6,
        max_hp: 8,
        mp: 0,
        max_mp: 0,
        attack: 8,
        defense: 5,
        agility: 10,
        wisdom: 12,
        ..Combatant::default()
    };
    state
}

fn read_eur_rom() -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let path = std::env::var_os("PLAYDQMJ1_ROM_EUR")
        .map(std::path::PathBuf::from)
        .ok_or("PLAYDQMJ1_ROM_EUR must hold the path of a EUR ROM")?;
    std::fs::read(&path)
        .map_err(|err| format!("PLAYDQMJ1_ROM_EUR {}: {err}", path.display()).into())
}

fn parse_rules(bytes: &[u8]) -> Result<BattleRules<'_>, Box<dyn std::error::Error>> {
    let rom = Rom::parse(bytes)?;
    let fs = rom.nitrofs();
    let dmg_raw = fs
        .file_by_path("DamageTbl.bin")
        .ok_or("missing DamageTbl.bin")??;
    let tok_raw = fs
        .file_by_path("TokugiDataTbl.bin")
        .ok_or("missing TokugiDataTbl.bin")??;
    Ok(BattleRules::new(
        DamageTable::parse(dmg_raw)?,
        TokugiTable::parse(tok_raw)?,
    ))
}

#[test]
#[ignore = "requires a EUR ROM in PLAYDQMJ1_ROM_EUR"]
fn resolves_turn_with_eur_rom_tables() -> Result<(), Box<dyn std::error::Error>> {
    let bytes = read_eur_rom()?;
    let rules = parse_rules(&bytes)?;
    let mut state = BattleState {
        mode: BattleMode::Solo,
        player_side_bit: 0,
        enemy_side_bit: 4,
        prng: BattlePrng::new(PrngState::new(100, 0xDEAD_BEEF), PrngState::default()),
        ..BattleState::default()
    };
    state.combatants[0] = sample_unit(0, 60, 22, 16, 18);
    state.combatants[4] = sample_unit(1, 35, 14, 10, 12);

    let mut events = EventBuffer::new();
    let summary = resolve_ordered_turn(
        &mut state,
        &[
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
        ],
        &rules,
        &mut events,
    )?;
    assert_eq!(summary.turn, 1);
    assert_eq!(summary.events_written, 2);
    assert_ne!(summary.pre_digest, summary.post_digest);
    assert!(summary.prng_draws >= 3);
    Ok(())
}

#[test]
#[ignore = "requires a EUR ROM in PLAYDQMJ1_ROM_EUR"]
fn resolves_first_battle_attack_turn_with_eur_rom_tables() -> Result<(), Box<dyn std::error::Error>>
{
    let bytes = read_eur_rom()?;
    let rules = parse_rules(&bytes)?;
    let mut state = first_battle_state();
    let mut events = EventBuffer::new();

    state.prng.solo = PrngState::new(0x425A, 0xE635_2858);
    resolve_action(
        &mut state,
        SlotAction {
            actor: 4,
            target: 0,
            kind: ActionKind::Attack,
            critical: false,
        },
        &rules,
        &mut events,
    )?;
    assert_eq!(state.prng.solo, PrngState::new(0x425C, 0xB55C_5975));
    assert_eq!(
        events.as_slice()[0].outcome,
        ActionOutcome::HitDamage { amount: 3 }
    );
    assert_eq!(state.combatants[0].hp, 26);
    assert!(
        !state.combatants[0]
            .flags
            .contains(CombatantFlags::WAKE_ON_DAMAGE)
    );

    state.prng.solo = PrngState::new(0x42E0, 0x9511_E697);
    resolve_action(
        &mut state,
        SlotAction {
            actor: 0,
            target: 4,
            kind: ActionKind::Attack,
            critical: false,
        },
        &rules,
        &mut events,
    )?;
    assert_eq!(state.prng.solo, PrngState::new(0x42E2, 0xFECD_06D1));
    assert_eq!(
        events.as_slice()[1].outcome,
        ActionOutcome::HitDamage { amount: 8 }
    );
    end_turn(&mut state);
    assert_eq!(state.combatants[4].hp, 0);
    assert!(
        !state.combatants[4]
            .flags
            .contains(CombatantFlags::WAKE_ON_DAMAGE)
    );
    assert_eq!(state.turn, 1);
    Ok(())
}

#[test]
#[ignore = "requires a EUR ROM in PLAYDQMJ1_ROM_EUR"]
fn resolves_first_battle_defend_turn_with_eur_rom_tables() -> Result<(), Box<dyn std::error::Error>>
{
    let bytes = read_eur_rom()?;
    let rules = parse_rules(&bytes)?;
    let mut state = first_battle_state();
    let mut events = EventBuffer::new();

    state.prng.solo = PrngState::new(0x4091, 0x14DE_BEC1);
    resolve_action(
        &mut state,
        SlotAction {
            actor: 0,
            target: 0,
            kind: ActionKind::Defend,
            critical: false,
        },
        &rules,
        &mut events,
    )?;
    assert_eq!(state.prng.solo, PrngState::new(0x4091, 0x14DE_BEC1));
    assert_eq!(events.as_slice()[0].outcome, ActionOutcome::Guarded);
    assert!(state.combatants[0].is_guarding());

    state.prng.solo = PrngState::new(0x40BC, 0x84F8_71E6);
    resolve_action(
        &mut state,
        SlotAction {
            actor: 4,
            target: 0,
            kind: ActionKind::Attack,
            critical: false,
        },
        &rules,
        &mut events,
    )?;
    assert_eq!(state.prng.solo, PrngState::new(0x40BE, 0xDA93_BAEA));
    assert_eq!(
        events.as_slice()[1].outcome,
        ActionOutcome::HitDamage { amount: 1 }
    );
    end_turn(&mut state);
    assert_eq!(state.combatants[0].hp, 28);
    assert_eq!(state.combatants[4].hp, 6);
    assert!(!state.combatants[0].is_guarding());
    assert!(
        !state.combatants[0]
            .flags
            .contains(CombatantFlags::WAKE_ON_DAMAGE)
    );
    assert!(
        state.combatants[4]
            .flags
            .contains(CombatantFlags::WAKE_ON_DAMAGE)
    );
    Ok(())
}

#[test]
#[ignore = "requires a EUR ROM in PLAYDQMJ1_ROM_EUR"]
fn resolves_items_scout_psyche_up_and_ai_with_eur_rom_tables()
-> Result<(), Box<dyn std::error::Error>> {
    let bytes = read_eur_rom()?;
    let rom = Rom::parse(&bytes)?;
    let fs = rom.nitrofs();
    let get = |name: &str| -> Result<&[u8], Box<dyn std::error::Error>> {
        Ok(fs.file_by_path(name).ok_or(name)??)
    };
    let ai = AiTables::parse(
        get("AI_ActionTBL.bin")?,
        get("AI_CorrectTbl.bin")?,
        get("AI_IntelTBL.bin")?,
        get("AI_PatternTbl.bin")?,
        get("AI_TargetSelectAllyTbl.bin")?,
        get("AI_TargetSelectEnemyTbl.bin")?,
        get("AI_TargetSelectItemTbl.bin")?,
    )?;
    assert_eq!(ai.pattern_group_count(), 131);
    let rules = BattleRules::new(
        DamageTable::parse(get("DamageTbl.bin")?)?,
        TokugiTable::parse(get("TokugiDataTbl.bin")?)?,
    )
    .with_items(
        DamageItemTable::parse(get("DamageItemTbl.bin")?)?,
        ItemTable::parse(get("ItemTbl.bin")?)?,
    )
    .with_ai(ai);

    let mut state = first_battle_state();
    state.combatants[4].initial_hp = 6;
    state.combatants[4].scout_rate = 100;
    assert_eq!(
        eval_scout_contribution_bp(7, &state.combatants[0], &state.combatants[4], 0),
        3_595
    );

    let mut ev = EventBuffer::new();
    state.prng.solo = PrngState::new(0x40A2, 0x06B5_028A);
    resolve_action(
        &mut state,
        SlotAction {
            actor: 0,
            target: 0,
            kind: ActionKind::PsycheUp,
            critical: false,
        },
        &rules,
        &mut ev,
    )?;
    assert_eq!(state.combatants[0].tension_stage, 1);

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
    let selection = select_ai_action(&ai, &rules, &state, 0, &mut cands, &mut prng);
    assert!(selection.action.is_some());
    Ok(())
}
