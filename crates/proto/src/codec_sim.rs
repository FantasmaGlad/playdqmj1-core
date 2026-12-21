use playdqmj1_sim::{
    ActionKind, BattleMode, BattlePrng, BattleState, Combatant, CombatantFlags, MAX_SLOTS,
    PrngState, RESISTANCE_COUNT, StatStages, StatusFlags,
};

use crate::codec::{Reader, Writer};
use crate::error::ProtoError;
use crate::types::{BattleTeamSnapshot, ClientAction, MAX_TEAM_SIZE, TeamMonster};

pub fn write_team(w: &mut Writer<'_>, team: &BattleTeamSnapshot) -> Result<(), ProtoError> {
    team.validate_bounds()?;
    w.write_u8(team.count)?;
    for monster in team.members() {
        write_monster(w, monster)?;
    }
    Ok(())
}

pub fn read_team(r: &mut Reader<'_>) -> Result<BattleTeamSnapshot, ProtoError> {
    let count = r.read_u8()?;
    let count_usize = usize::from(count);
    if count_usize == 0 || count_usize > MAX_TEAM_SIZE {
        return Err(ProtoError::InvalidTeamSize {
            count,
            max: MAX_TEAM_SIZE,
        });
    }
    let mut members = [TeamMonster::default(); MAX_TEAM_SIZE];
    for (idx, slot) in members.iter_mut().take(count_usize).enumerate() {
        let monster = read_monster(r)?;
        monster.validate_bounds(u8::try_from(idx).unwrap_or(0))?;
        *slot = monster;
    }
    Ok(BattleTeamSnapshot { count, members })
}

fn write_monster(w: &mut Writer<'_>, m: &TeamMonster) -> Result<(), ProtoError> {
    w.write_u16(m.species_id)?;
    w.write_u8(m.level)?;
    w.write_u16(m.max_hp)?;
    w.write_u16(m.max_mp)?;
    w.write_u16(m.attack)?;
    w.write_u16(m.defense)?;
    w.write_u16(m.agility)?;
    w.write_u16(m.wisdom)?;
    w.write_slice(&m.resistances)?;
    w.write_u8(m.evasion_tier)?;
    w.write_u8(m.crit_denom)
}

fn read_monster(r: &mut Reader<'_>) -> Result<TeamMonster, ProtoError> {
    Ok(TeamMonster {
        species_id: r.read_u16()?,
        level: r.read_u8()?,
        max_hp: r.read_u16()?,
        max_mp: r.read_u16()?,
        attack: r.read_u16()?,
        defense: r.read_u16()?,
        agility: r.read_u16()?,
        wisdom: r.read_u16()?,
        resistances: r.read_array::<RESISTANCE_COUNT>()?,
        evasion_tier: r.read_u8()?,
        crit_denom: r.read_u8()?,
    })
}

pub fn write_client_action(w: &mut Writer<'_>, action: &ClientAction) -> Result<(), ProtoError> {
    if usize::from(action.actor) >= MAX_SLOTS {
        return Err(ProtoError::InvalidSlot(action.actor));
    }
    if usize::from(action.target) >= MAX_SLOTS {
        return Err(ProtoError::InvalidSlot(action.target));
    }
    w.write_u8(action.actor)?;
    w.write_u8(action.target)?;
    let (tag, arg) = match action.kind {
        ActionKind::Attack => (0, 0),
        ActionKind::Defend => (1, 0),
        ActionKind::PsycheUp => (2, 0),
        ActionKind::Skill(id) => (3, id),
        ActionKind::Item(id) => (4, id),
    };
    w.write_u8(tag)?;
    w.write_u8(arg)
}

pub fn read_client_action(r: &mut Reader<'_>) -> Result<ClientAction, ProtoError> {
    let actor = r.read_u8()?;
    let target = r.read_u8()?;
    if usize::from(actor) >= MAX_SLOTS {
        return Err(ProtoError::InvalidSlot(actor));
    }
    if usize::from(target) >= MAX_SLOTS {
        return Err(ProtoError::InvalidSlot(target));
    }
    let tag = r.read_u8()?;
    let arg = r.read_u8()?;
    let kind = match (tag, arg) {
        (0, 0) => ActionKind::Attack,
        (1, 0) => ActionKind::Defend,
        (2, 0) => ActionKind::PsycheUp,
        (3, id) => ActionKind::Skill(id),
        (4, id) => ActionKind::Item(id),
        _ => return Err(ProtoError::InvalidActionKind(tag)),
    };
    Ok(ClientAction {
        actor,
        target,
        kind,
    })
}

pub fn write_battle_state(w: &mut Writer<'_>, state: &BattleState) -> Result<(), ProtoError> {
    w.write_u8(state.mode as u8)?;
    w.write_u16(state.turn)?;
    w.write_u8(state.player_side_bit)?;
    w.write_u8(state.enemy_side_bit)?;
    w.write_u32(state.prng.solo.counter)?;
    w.write_u32(state.prng.solo.value)?;
    w.write_u32(state.prng.synced.counter)?;
    w.write_u32(state.prng.synced.value)?;
    w.write_u32(state.prng.draws)?;
    for unit in &state.combatants {
        write_combatant(w, unit)?;
    }
    Ok(())
}

pub fn read_battle_state(r: &mut Reader<'_>) -> Result<BattleState, ProtoError> {
    let mode = decode_battle_mode(r.read_u8()?)?;
    let turn = r.read_u16()?;
    let player_side_bit = r.read_u8()?;
    let enemy_side_bit = r.read_u8()?;
    let solo = PrngState::new(r.read_u32()?, r.read_u32()?);
    let synced = PrngState::new(r.read_u32()?, r.read_u32()?);
    let draws = r.read_u32()?;
    let mut prng = BattlePrng::new(solo, synced);
    prng.draws = draws;
    let mut combatants = [Combatant::default(); MAX_SLOTS];
    for slot in &mut combatants {
        *slot = read_combatant(r)?;
    }
    Ok(BattleState {
        mode,
        turn,
        player_side_bit,
        enemy_side_bit,
        prng,
        combatants,
    })
}

const fn decode_battle_mode(raw: u8) -> Result<BattleMode, ProtoError> {
    match raw {
        0x00 => Ok(BattleMode::Solo),
        0x02 => Ok(BattleMode::Arena),
        0x40 => Ok(BattleMode::WifiA),
        0x41 => Ok(BattleMode::WifiB),
        0x80 => Ok(BattleMode::WifiSynced),
        _ => Err(ProtoError::InvalidBattleMode(raw)),
    }
}

fn write_combatant(w: &mut Writer<'_>, c: &Combatant) -> Result<(), ProtoError> {
    w.write_u8(c.flags.bits())?;
    w.write_u16(c.status.bits())?;
    w.write_i8(c.stat_stages.attack)?;
    w.write_i8(c.stat_stages.defense)?;
    w.write_i8(c.stat_stages.agility)?;
    w.write_i8(c.stat_stages.wisdom)?;
    w.write_u8(c.side)?;
    w.write_u16(c.species_id)?;
    w.write_u8(c.level)?;
    w.write_u16(c.hp)?;
    w.write_u16(c.max_hp)?;
    w.write_u16(c.initial_hp)?;
    w.write_u16(c.mp)?;
    w.write_u16(c.max_mp)?;
    w.write_u16(c.attack)?;
    w.write_u16(c.defense)?;
    w.write_u16(c.agility)?;
    w.write_u16(c.wisdom)?;
    w.write_slice(&c.resistances)?;
    w.write_u8(c.barrier_level)?;
    w.write_u8(c.tension_stage)?;
    w.write_u8(c.element_boost_mask)?;
    w.write_u8(c.scout_rate)?;
    w.write_u8(c.ai_tactic)?;
    w.write_u8(c.ai_intel)?;
    w.write_u8(c.evasion_tier)?;
    w.write_u8(c.crit_denom)?;
    w.write_slice(&c.status_turns)
}

fn read_combatant(r: &mut Reader<'_>) -> Result<Combatant, ProtoError> {
    Ok(Combatant {
        flags: CombatantFlags::new(r.read_u8()?),
        status: StatusFlags::new(r.read_u16()?),
        stat_stages: StatStages {
            attack: r.read_i8()?,
            defense: r.read_i8()?,
            agility: r.read_i8()?,
            wisdom: r.read_i8()?,
        },
        side: r.read_u8()?,
        species_id: r.read_u16()?,
        level: r.read_u8()?,
        hp: r.read_u16()?,
        max_hp: r.read_u16()?,
        initial_hp: r.read_u16()?,
        mp: r.read_u16()?,
        max_mp: r.read_u16()?,
        attack: r.read_u16()?,
        defense: r.read_u16()?,
        agility: r.read_u16()?,
        wisdom: r.read_u16()?,
        resistances: r.read_array::<RESISTANCE_COUNT>()?,
        barrier_level: r.read_u8()?,
        tension_stage: r.read_u8()?,
        element_boost_mask: r.read_u8()?,
        scout_rate: r.read_u8()?,
        ai_tactic: r.read_u8()?,
        ai_intel: r.read_u8()?,
        evasion_tier: r.read_u8()?,
        crit_denom: r.read_u8()?,
        status_turns: r.read_array::<4>()?,
    })
}
