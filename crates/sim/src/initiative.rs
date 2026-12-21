use crate::prng::BattlePrng;
use crate::rules::{FLAG_FAST_PRIORITY, TOKUGI_DEFEND};
use crate::state::Combatant;

pub const TOKUGI_PRIORITY_MAX: u8 = 0xF6;
pub const TOKUGI_PRIORITY_7000: u8 = 0xC1;
pub const TOKUGI_PRIORITY_6000: u8 = 0x45;
pub const TOKUGI_PRIORITY_5000: u8 = 0x93;
pub const TOKUGI_PRIORITY_4000_ALT: u8 = 0x95;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct InitiativeEntry {
    pub action_index: u8,
    pub tokugi_id: u8,
    pub score: i16,
}

const fn clamp_i16(v: i32) -> i16 {
    if v > i16::MAX as i32 {
        i16::MAX
    } else if v < i16::MIN as i32 {
        i16::MIN
    } else {
        let b = v.to_le_bytes();
        i16::from_le_bytes([b[0], b[1]])
    }
}

pub fn compute_initiative_score(
    slot: u8,
    combatant: &Combatant,
    tokugi_id: u8,
    tokugi_flags: u32,
    prng: &mut BattlePrng,
    synced: bool,
) -> i16 {
    let roll = i32::try_from(prng.next_u32(synced) % 51).unwrap_or(0);
    let agi = i32::from(combatant.effective_agility());
    let base = (agi * (50 + roll)) / 100;
    let total = match tokugi_id {
        TOKUGI_PRIORITY_MAX => 10_000 + (100 - i32::from(slot)),
        TOKUGI_PRIORITY_7000 => base + 7_000,
        TOKUGI_PRIORITY_6000 => base + 6_000,
        TOKUGI_PRIORITY_5000 => base + 5_000,
        TOKUGI_PRIORITY_4000_ALT | TOKUGI_DEFEND => base + 4_000,
        _ if (tokugi_flags & FLAG_FAST_PRIORITY) != 0 => base + 3_000,
        _ => base,
    };
    clamp_i16(total)
}

pub fn sort_turn_order(entries: &mut [InitiativeEntry], prng: &mut BattlePrng, synced: bool) {
    let len = entries.len();
    for i in 0..len {
        for j in i..len {
            let swap = match entries[i].score.cmp(&entries[j].score) {
                core::cmp::Ordering::Less => true,
                core::cmp::Ordering::Equal => (prng.next_u32(synced) & 1) != 0,
                core::cmp::Ordering::Greater => false,
            };
            if swap {
                entries.swap(i, j);
            }
        }
    }
}
