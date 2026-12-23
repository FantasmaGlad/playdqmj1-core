use crate::aim::MAX_INSTINCT;
use crate::coded::coded_enum;
use crate::digest::Fnv1a64;
use crate::error::SimError;
use crate::fighter::{Fighter, Standing};
use crate::prng::{BattlePrng, PrngState};
use crate::spec::Inventory;
use crate::view::{FoeView, MonsterView, SideView};

pub const MAX_SLOTS: usize = 8;
pub(crate) const SIDE_COUNT: usize = 2;
pub const SIDE_SLOTS: usize = MAX_SLOTS / SIDE_COUNT;
pub const MAX_TEAM_SIZE: usize = SIDE_SLOTS - 1;
pub const RESISTANCE_COUNT: usize = 28;

coded_enum! {
    StatKind {
        Attack,
        Defense,
        Agility,
        Wisdom,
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
    pub const fn from_raw(raw: u8) -> Option<Self> {
        Some(match raw {
            0x00 => Self::Solo,
            0x02 => Self::Arena,
            0x40 => Self::WifiA,
            0x41 => Self::WifiB,
            0x80 => Self::WifiSynced,
            _ => return None,
        })
    }

    pub const fn uses_synced_prng(self) -> bool {
        matches!(self, Self::WifiA | Self::WifiB | Self::WifiSynced)
    }

    pub(crate) const fn is_solo(self) -> bool {
        matches!(self, Self::Solo)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Side {
    pub headwind: bool,
    pub sealed: bool,
    pub interceptor: Option<u8>,
    pub items: Inventory,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Trail {
    pub actor: u8,
    pub skill: u8,
    pub target: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BattleState {
    pub(crate) mode: BattleMode,
    pub(crate) turn: u16,
    pub(crate) prng: BattlePrng,
    pub(crate) fighters: [Fighter; MAX_SLOTS],
    pub(crate) sides: [Side; SIDE_COUNT],
    pub(crate) trail: Trail,
}

pub(crate) const fn side_of(slot: u8) -> usize {
    (slot as usize / SIDE_SLOTS) & 1
}

pub(crate) const fn first_slot(side: usize) -> u8 {
    if side == 0 {
        0
    } else {
        SIDE_SLOTS.to_le_bytes()[0]
    }
}

pub const fn item_slot(side: u8) -> u8 {
    first_slot((side & 1) as usize) + MAX_TEAM_SIZE.to_le_bytes()[0]
}

impl BattleState {
    pub const fn mode(&self) -> BattleMode {
        self.mode
    }

    pub const fn turn(&self) -> u16 {
        self.turn
    }

    pub const fn prng(&self) -> &BattlePrng {
        &self.prng
    }

    pub const fn generator(&self) -> PrngState {
        self.prng.generator(self.mode.uses_synced_prng())
    }

    pub const fn set_prng(&mut self, prng: BattlePrng) {
        self.prng = prng;
    }

    pub fn set_instinct(&mut self, slot: u8, instinct: u8) -> Result<(), SimError> {
        self.occupied(slot)?;
        if instinct > MAX_INSTINCT {
            return Err(SimError::InvalidMind { slot });
        }
        self.fighters[usize::from(slot)].instinct = instinct;
        Ok(())
    }

    pub(crate) fn occupied(&self, slot: u8) -> Result<&Fighter, SimError> {
        let fighter = self
            .fighters
            .get(usize::from(slot))
            .ok_or(SimError::InvalidSlot { slot })?;
        match fighter.standing {
            Standing::Up | Standing::Down => Ok(fighter),
            Standing::Absent | Standing::Gone => Err(SimError::InactiveSlot { slot }),
        }
    }

    pub fn monster_view(&self, slot: u8) -> Option<MonsterView> {
        let fighter = self.present(slot)?;
        Some(MonsterView {
            slot,
            species_id: fighter.species_id,
            level: fighter.level,
            hp: fighter.hp,
            max_hp: fighter.max_hp,
            mp: fighter.mp,
            max_mp: fighter.max_mp,
            attack: fighter.current.attack,
            defense: fighter.current.defense,
            agility: fighter.current.agility,
            wisdom: fighter.current.wisdom,
            learned_skill: fighter.learned_skill(),
            tension: fighter.tension,
            stages: fighter.stages,
            effects: fighter.effects,
        })
    }

    pub fn foe_view(&self, slot: u8) -> Option<FoeView> {
        let fighter = self.present(slot)?;
        Some(FoeView {
            slot,
            species_id: fighter.species_id,
            alive: fighter.is_up(),
            tension: fighter.tension,
            stages: fighter.stages.without_turns(),
            effects: fighter.effects.without_turns(),
        })
    }

    pub fn side_view(&self, side: u8) -> Option<SideView> {
        let side = self.sides.get(usize::from(side))?;
        Some(SideView {
            headwind: side.headwind,
            sealed: side.sealed,
            interceptor: side.interceptor,
        })
    }

    pub fn inventory(&self, side: u8) -> Option<&Inventory> {
        self.sides.get(usize::from(side)).map(|side| &side.items)
    }

    pub fn learned_skill(&self, slot: u8) -> Option<u8> {
        self.present(slot)?.learned_skill()
    }

    fn present(&self, slot: u8) -> Option<&Fighter> {
        self.fighters
            .get(usize::from(slot))
            .filter(|fighter| fighter.standing != Standing::Absent)
    }

    pub fn state_digest(&self) -> u64 {
        let mut hasher = Fnv1a64::new();
        hasher.write(&[
            self.mode as u8,
            self.trail.actor,
            self.trail.skill,
            self.trail.target,
        ]);
        hasher.write_halves(&[self.turn]);
        hasher.write_words(&[
            self.prng.solo.counter,
            self.prng.solo.value,
            self.prng.synced.counter,
            self.prng.synced.value,
        ]);
        for fighter in &self.fighters {
            fighter.hash_into(&mut hasher);
        }
        for side in &self.sides {
            hasher.write(&[
                u8::from(side.headwind),
                u8::from(side.sealed),
                side.interceptor.map_or(0, |slot| slot + 1),
            ]);
            for stack in side.items.as_slice() {
                hasher.write(&[stack.item_id, stack.count]);
            }
            hasher.write(&[u8::MAX]);
        }
        hasher.finish()
    }
}
