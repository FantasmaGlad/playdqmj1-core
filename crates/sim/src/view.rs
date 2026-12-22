use crate::effects::{EffectSet, StageSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MonsterView {
    pub slot: u8,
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
    pub learned_skill: Option<u8>,
    pub tension: u8,
    pub stages: StageSet,
    pub effects: EffectSet,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FoeView {
    pub slot: u8,
    pub species_id: u16,
    pub alive: bool,
    pub tension: u8,
    pub stages: StageSet,
    pub effects: EffectSet,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SideView {
    pub headwind: bool,
    pub sealed: bool,
    pub interceptor: Option<u8>,
}
