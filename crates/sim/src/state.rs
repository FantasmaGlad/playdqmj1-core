use crate::error::SimError;
use crate::prng::BattlePrng;

pub const MAX_SLOTS: usize = 8;
pub const RESISTANCE_COUNT: usize = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CombatantFlags(u8);

impl CombatantFlags {
    pub const ACTIVE: u8 = 1 << 0;
    pub const GUARDING: u8 = 1 << 1;
    pub const CRITICAL_READY: u8 = 1 << 2;
    pub const RESIST_SHIFT_DOWN: u8 = 1 << 3;
    pub const RESIST_SHIFT_UP: u8 = 1 << 4;
    pub const WAKE_ON_DAMAGE: u8 = 1 << 5;
    pub const TENSION_IMMUNE: u8 = 1 << 6;

    pub const fn new(bits: u8) -> Self {
        Self(bits)
    }

    pub const fn bits(self) -> u8 {
        self.0
    }

    pub const fn contains(self, mask: u8) -> bool {
        (self.0 & mask) != 0
    }

    pub const fn set(&mut self, mask: u8, value: bool) {
        if value {
            self.0 |= mask;
        } else {
            self.0 &= !mask;
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum BattleMode {
    #[default]
    Solo = 0x00,
    Arena = 0x02,
    WifiA = 0x40,
    WifiB = 0x41,
    WifiSynced = 0x80,
}

impl BattleMode {
    pub const fn from_raw(raw: u8) -> Self {
        match raw {
            0x02 => Self::Arena,
            0x40 => Self::WifiA,
            0x41 => Self::WifiB,
            0x80 => Self::WifiSynced,
            _ => Self::Solo,
        }
    }

    pub const fn uses_synced_prng(self) -> bool {
        matches!(self, Self::WifiA | Self::WifiB | Self::WifiSynced)
    }

    pub const fn uses_player_power_column(self) -> bool {
        matches!(
            self,
            Self::Arena | Self::WifiA | Self::WifiB | Self::WifiSynced
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Combatant {
    pub flags: CombatantFlags,
    pub side: u8,
    pub species_id: u16,
    pub level: u8,
    pub hp: u16,
    pub max_hp: u16,
    pub mp: u16,
    pub max_mp: u16,
    pub attack: u16,
    pub defense: u16,
    pub agility: u16,
    pub wisdom: u16,
    pub resistances: [u8; RESISTANCE_COUNT],
    pub barrier_level: u8,
    pub tension_stage: u8,
    pub element_boost_mask: u8,
}

impl Default for Combatant {
    fn default() -> Self {
        Self {
            flags: CombatantFlags::default(),
            side: 0,
            species_id: 0,
            level: 1,
            hp: 0,
            max_hp: 0,
            mp: 0,
            max_mp: 0,
            attack: 0,
            defense: 0,
            agility: 0,
            wisdom: 0,
            resistances: [1; RESISTANCE_COUNT],
            barrier_level: 0,
            tension_stage: 0,
            element_boost_mask: 0,
        }
    }
}

impl Combatant {
    pub const fn is_active(&self) -> bool {
        self.flags.contains(CombatantFlags::ACTIVE)
    }

    pub const fn is_alive(&self) -> bool {
        self.is_active() && self.hp > 0
    }

    pub const fn is_guarding(&self) -> bool {
        self.flags.contains(CombatantFlags::GUARDING)
    }

    pub const fn resistance_at(&self, element: u8) -> u8 {
        let idx = element as usize;
        if idx < RESISTANCE_COUNT {
            self.resistances[idx]
        } else {
            1
        }
    }

    pub fn hash_into(&self, hasher: &mut Fnv1a64) {
        hasher.write_u8(self.flags.bits());
        hasher.write_u8(self.side);
        hasher.write_u16(self.species_id);
        hasher.write_u8(self.level);
        hasher.write_u16(self.hp);
        hasher.write_u16(self.max_hp);
        hasher.write_u16(self.mp);
        hasher.write_u16(self.max_mp);
        hasher.write_u16(self.attack);
        hasher.write_u16(self.defense);
        hasher.write_u16(self.agility);
        hasher.write_u16(self.wisdom);
        hasher.write_bytes(&self.resistances);
        hasher.write_u8(self.barrier_level);
        hasher.write_u8(self.tension_stage);
        hasher.write_u8(self.element_boost_mask);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BattleState {
    pub mode: BattleMode,
    pub turn: u16,
    pub player_side_bit: u8,
    pub enemy_side_bit: u8,
    pub prng: BattlePrng,
    pub combatants: [Combatant; MAX_SLOTS],
}

impl BattleState {
    pub const fn slot(&self, slot: u8) -> Result<&Combatant, SimError> {
        let idx = slot as usize;
        if idx >= MAX_SLOTS {
            return Err(SimError::InvalidSlot { slot });
        }
        Ok(&self.combatants[idx])
    }

    pub const fn slot_mut(&mut self, slot: u8) -> Result<&mut Combatant, SimError> {
        let idx = slot as usize;
        if idx >= MAX_SLOTS {
            return Err(SimError::InvalidSlot { slot });
        }
        Ok(&mut self.combatants[idx])
    }

    pub fn state_digest(&self) -> u64 {
        let mut hasher = Fnv1a64::new();
        hasher.write_u8(self.mode as u8);
        hasher.write_u16(self.turn);
        hasher.write_u8(self.player_side_bit);
        hasher.write_u8(self.enemy_side_bit);
        hasher.write_u32(self.prng.solo.counter);
        hasher.write_u32(self.prng.solo.value);
        hasher.write_u32(self.prng.synced.counter);
        hasher.write_u32(self.prng.synced.value);
        hasher.write_u32(self.prng.draws);
        for c in &self.combatants {
            c.hash_into(&mut hasher);
        }
        hasher.finish()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fnv1a64(u64);

impl Fnv1a64 {
    pub const fn new() -> Self {
        Self(0xCBF2_9CE4_8422_2325)
    }

    pub fn write_bytes(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 ^= u64::from(b);
            self.0 = self.0.wrapping_mul(0x0000_0100_0000_01B3);
        }
    }

    pub fn write_u8(&mut self, v: u8) {
        self.write_bytes(&[v]);
    }

    pub fn write_u16(&mut self, v: u16) {
        self.write_bytes(&v.to_le_bytes());
    }

    pub fn write_u32(&mut self, v: u32) {
        self.write_bytes(&v.to_le_bytes());
    }

    pub const fn finish(self) -> u64 {
        self.0
    }
}

impl Default for Fnv1a64 {
    fn default() -> Self {
        Self::new()
    }
}
