use crate::prng::BattlePrng;
use crate::rules::{
    FLAG_BARRIER_HALVED, FLAG_GUARD_HALVED, TENSION_FLAG_LEVEL_BONUS, TENSION_FLAG_SCALE,
    TokugiProfile,
};
use crate::state::{BattleMode, Combatant, CombatantFlags};

const TENSION_SIDE0: [i32; 5] = [100, 170, 300, 500, 750];
const TENSION_SIDE1: [i32; 5] = [100, 150, 250, 350, 500];

const RES_NORMAL: [i32; 8] = [150, 100, 75, 50, 25, 0, 100, 100];
const RES_PHYS: [i32; 8] = [210, 100, 85, 60, 35, 0, 100, 100];
const RES_GUARD_TIER: [i32; 8] = [100, 75, 50, 25, 0, 0, 100, 100];
const RES_UP_TIER: [i32; 8] = [250, 150, 100, 75, 50, 10, 50, 50];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResistanceOutcome {
    Damage(i16),
    Immune,
    Bounced(i16),
    Absorbed(i16),
}

pub(crate) const fn saturate_i16(v: i32) -> i16 {
    if v > i16::MAX as i32 {
        i16::MAX
    } else if v < i16::MIN as i32 {
        i16::MIN
    } else {
        let bytes = v.to_le_bytes();
        i16::from_le_bytes([bytes[0], bytes[1]])
    }
}

fn clamp_cap(amount: i16, cap: u16) -> i16 {
    if cap == 0xFFFF {
        return amount;
    }
    let cap_i32 = i32::from(cap);
    if i32::from(amount) > cap_i32 {
        saturate_i16(cap_i32)
    } else {
        amount
    }
}

fn apply_tension(
    base: i16,
    attacker: &Combatant,
    target: &Combatant,
    profile: &TokugiProfile,
    mode: BattleMode,
    attacker_slot: u8,
) -> i16 {
    if (profile.tension_flags & TENSION_FLAG_SCALE) == 0
        || target.flags.contains(CombatantFlags::TENSION_IMMUNE)
    {
        return base;
    }
    let stage = usize::from(attacker.tension_stage & 0x07);
    if stage == 0 || stage >= TENSION_SIDE0.len() {
        return base;
    }
    let table = if mode.uses_player_power_column() || (attacker_slot >> 2) == 0 {
        &TENSION_SIDE0
    } else {
        &TENSION_SIDE1
    };
    let mut scaled = (i32::from(base) * table[stage]) / 100;
    if (profile.tension_flags & TENSION_FLAG_LEVEL_BONUS) != 0 {
        let lvl_bonus = (i32::from(attacker.level) / 5) + 1;
        scaled += lvl_bonus * i32::try_from(stage).unwrap_or(0);
    }
    saturate_i16(scaled)
}

pub fn eval_physical_base(
    attacker: &Combatant,
    defender: &Combatant,
    profile: &TokugiProfile,
    mode: BattleMode,
    attacker_slot: u8,
    prng: &mut BattlePrng,
) -> i16 {
    let synced = mode.uses_synced_prng();
    let atk = i32::from(attacker.effective_attack());
    let def = i32::from(defender.effective_defense());
    let half_def = def >> 1;
    let base = (atk - half_def) >> 1;
    let raw = if base < 1 {
        saturate_i16(i32::try_from(prng.next_u32(synced) & 1).unwrap_or(0))
    } else if base <= (atk >> 4) || half_def >= atk {
        let bound = u32::try_from(atk >> 4).unwrap_or(0);
        let rem = prng.next_rem(synced, bound);
        saturate_i16(i32::try_from(rem).unwrap_or(0))
    } else {
        let r1 = prng.next_u32(synced);
        let r2 = prng.next_u32(synced);
        let spread = u32::try_from(base >> 3).unwrap_or(0);
        let rem1 = if spread == 0 { 0 } else { r1 % spread };
        let jitter = i32::try_from(rem1).unwrap_or(0) - (base >> 4);
        let fine = i32::try_from(r2 % 3).unwrap_or(0) - 1;
        saturate_i16(base + jitter + fine)
    };
    let boosted = apply_tension(raw, attacker, defender, profile, mode, attacker_slot);
    clamp_cap(boosted, profile.damage_cap)
}

pub fn eval_critical_base(
    attacker: &Combatant,
    defender: &Combatant,
    profile: &TokugiProfile,
    mode: BattleMode,
    attacker_slot: u8,
    enemy_side_bit: u8,
    prng: &mut BattlePrng,
) -> i16 {
    let roll = i32::try_from(prng.next_u32(mode.uses_synced_prng()) % 10).unwrap_or(0);
    let atk = i32::from(attacker.effective_attack());
    let crit = saturate_i16((atk * (95 + roll)) / 100);
    if (profile.tension_flags & TENSION_FLAG_SCALE) == 0 {
        return crit;
    }
    let normal = if (profile.flags & 1) != 0 {
        eval_physical_base(attacker, defender, profile, mode, attacker_slot, prng)
    } else {
        eval_spell_base(
            attacker,
            defender,
            profile,
            mode,
            attacker_slot,
            enemy_side_bit,
            prng,
        )
    };
    let floor = saturate_i16((i32::from(normal) * 120) / 100);
    if crit < floor { floor } else { crit }
}

fn select_spell_power(
    profile: &TokugiProfile,
    mode: BattleMode,
    attacker_slot: u8,
    enemy_side_bit: u8,
) -> (i32, i32) {
    let use_enemy = !mode.uses_player_power_column() && (attacker_slot & 4) == enemy_side_bit;
    if use_enemy {
        (
            i32::from(profile.solo_enemy_min),
            i32::from(profile.solo_enemy_max),
        )
    } else {
        (i32::from(profile.player_min), i32::from(profile.player_max))
    }
}

pub fn eval_spell_base(
    attacker: &Combatant,
    defender: &Combatant,
    profile: &TokugiProfile,
    mode: BattleMode,
    attacker_slot: u8,
    enemy_side_bit: u8,
    prng: &mut BattlePrng,
) -> i16 {
    let synced = mode.uses_synced_prng();
    let (min_pow, max_pow) = select_spell_power(profile, mode, attacker_slot, enemy_side_bit);
    let min_wis = i32::from(profile.min_wisdom);
    let max_wis = i32::from(profile.max_wisdom);
    let base = if min_wis == 0 && max_wis == 0 {
        let span = u32::try_from(max_pow - min_pow + 1).unwrap_or(0);
        let rem = i32::try_from(prng.next_rem(synced, span)).unwrap_or(0);
        saturate_i16(min_pow + rem)
    } else {
        let wis = i32::from(attacker.effective_wisdom());
        if wis < min_wis {
            saturate_i16(min_pow)
        } else if wis > max_wis {
            saturate_i16(max_pow)
        } else {
            let denom = max_wis - min_wis;
            let pct = if denom == 0 {
                0
            } else {
                i32::from(saturate_i16(((wis - min_wis) * 100) / denom))
            };
            let delta = (pct * (max_pow - min_pow)) / 100;
            saturate_i16(min_pow + delta)
        }
    };
    let var = i32::from(profile.variance);
    let var_span = u32::try_from((var << 1) + 1).unwrap_or(1);
    let roll = i32::try_from(prng.next_rem(synced, var_span)).unwrap_or(0) - var;
    let varied = i32::from(saturate_i16(i32::from(base) + roll));
    let non_neg = if varied < 0 { 0 } else { saturate_i16(varied) };
    let boosted = apply_tension(non_neg, attacker, defender, profile, mode, attacker_slot);
    clamp_cap(boosted, profile.damage_cap)
}

fn resistance_table(category: u8, shift_level: u8) -> Option<&'static [i32; 8]> {
    match category {
        5 => match shift_level {
            0 => Some(&RES_GUARD_TIER),
            2 => Some(&RES_UP_TIER),
            _ => Some(&RES_NORMAL),
        },
        6 => match shift_level {
            0 => Some(&RES_GUARD_TIER),
            2 => Some(&RES_UP_TIER),
            _ => Some(&RES_PHYS),
        },
        7 => Some(&RES_GUARD_TIER),
        8 => Some(&RES_UP_TIER),
        _ => None,
    }
}

pub fn apply_resistance_and_guard(
    raw: i16,
    defender: &Combatant,
    profile: &TokugiProfile,
    mode: BattleMode,
    target_slot: u8,
    player_side_bit: u8,
) -> ResistanceOutcome {
    let use_primary = (target_slot & 4) == player_side_bit || mode.uses_player_power_column();
    let category = if use_primary {
        profile.resist_category_primary
    } else {
        profile.resist_category_secondary
    };
    let mut shift: u8 = 1;
    if defender.flags.contains(CombatantFlags::RESIST_SHIFT_DOWN) {
        shift = shift.saturating_sub(1);
    }
    if defender.flags.contains(CombatantFlags::RESIST_SHIFT_UP) {
        shift = shift.saturating_add(1).min(2);
    }
    let Some(table) = resistance_table(category, shift) else {
        return apply_barrier_and_guard(raw, defender, profile);
    };
    let tier = usize::from(defender.resistance_at(profile.element).min(7));
    let mut scaled = saturate_i16((i32::from(raw) * table[tier]) / 100);
    if (profile.flags & FLAG_BARRIER_HALVED) != 0 {
        scaled = match defender.barrier_level {
            1 => scaled >> 1,
            2 => scaled >> 2,
            _ => scaled,
        };
    }
    if tier == 7 {
        return ResistanceOutcome::Absorbed(scaled);
    }
    if tier == 6 {
        return ResistanceOutcome::Bounced(scaled);
    }
    if tier == 5 && scaled == 0 {
        return ResistanceOutcome::Immune;
    }
    apply_guard_only(scaled, defender, profile)
}

fn apply_barrier_and_guard(
    mut amount: i16,
    defender: &Combatant,
    profile: &TokugiProfile,
) -> ResistanceOutcome {
    if (profile.flags & FLAG_BARRIER_HALVED) != 0 {
        amount = match defender.barrier_level {
            1 => amount >> 1,
            2 => amount >> 2,
            _ => amount,
        };
    }
    apply_guard_only(amount, defender, profile)
}

fn apply_guard_only(
    mut amount: i16,
    defender: &Combatant,
    profile: &TokugiProfile,
) -> ResistanceOutcome {
    if (profile.flags & FLAG_GUARD_HALVED) != 0 && defender.is_guarding() {
        amount >>= 1;
    }
    ResistanceOutcome::Damage(amount)
}
