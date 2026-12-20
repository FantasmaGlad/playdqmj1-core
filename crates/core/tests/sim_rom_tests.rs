use playdqmj1_core::formats::tables::growth::DamageTable;
use playdqmj1_core::formats::tables::skill::TokugiTable;
use playdqmj1_core::nds::Rom;
use playdqmj1_core::sim::{
    ActionKind, ActionOutcome, BattleMode, BattlePrng, BattleRules, BattleState, Combatant,
    CombatantFlags, EventBuffer, PrngState, SlotAction, end_turn, resolve_action, resolve_turn,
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

fn read_eur_rom_if_present() -> Result<Option<Vec<u8>>, Box<dyn std::error::Error>> {
    let rom_path = std::path::Path::new("../../../roms/eur/dqmj1-eur.nds");
    if !rom_path.is_file() {
        return Ok(None);
    }
    Ok(Some(std::fs::read(rom_path)?))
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
fn resolves_turn_with_real_eur_rom_tables_when_present() -> Result<(), Box<dyn std::error::Error>> {
    let Some(bytes) = read_eur_rom_if_present()? else {
        return Ok(());
    };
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
    let summary = resolve_turn(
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
fn resolves_first_battle_attack_turn_with_eur_rom_tables() -> Result<(), Box<dyn std::error::Error>>
{
    let Some(bytes) = read_eur_rom_if_present()? else {
        return Ok(());
    };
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
fn resolves_first_battle_defend_turn_with_eur_rom_tables() -> Result<(), Box<dyn std::error::Error>>
{
    let Some(bytes) = read_eur_rom_if_present()? else {
        return Ok(());
    };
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
