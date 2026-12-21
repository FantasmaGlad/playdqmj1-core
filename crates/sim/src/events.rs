use crate::error::SimError;
use crate::rules::{TOKUGI_DEFEND, TOKUGI_NORMAL_ATTACK, TOKUGI_PSYCHE_UP};
use crate::state::StatKind;

pub const MAX_TURN_EVENTS: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionKind {
    Attack,
    Defend,
    PsycheUp,
    Skill(u8),
    Item(u8),
}

impl ActionKind {
    pub const fn tokugi_id(self) -> u8 {
        match self {
            Self::Attack => TOKUGI_NORMAL_ATTACK,
            Self::Defend => TOKUGI_DEFEND,
            Self::PsycheUp => TOKUGI_PSYCHE_UP,
            Self::Skill(id) | Self::Item(id) => id,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlotAction {
    pub actor: u8,
    pub target: u8,
    pub kind: ActionKind,
    pub critical: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionOutcome {
    HitDamage { amount: u16 },
    CriticalDamage { amount: u16 },
    Absorbed { amount: u16 },
    Bounced { amount: u16 },
    Immune,
    Guarded,
    TensionUp { stage: u8 },
    Healed { amount: u16 },
    CuredStatus,
    StatChanged { stat: StatKind, stage: i8 },
    Evaded,
    StatusBlocked,
    PoisonTick { amount: u16 },
    ScoutAttempt { percent_bp: u16, succeeded: bool },
    SkippedDead,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BattleEvent {
    pub actor: u8,
    pub target: u8,
    pub tokugi_id: u8,
    pub outcome: ActionOutcome,
    pub target_hp_after: u16,
}

impl Default for BattleEvent {
    fn default() -> Self {
        Self {
            actor: 0,
            target: 0,
            tokugi_id: 0,
            outcome: ActionOutcome::SkippedDead,
            target_hp_after: 0,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct EventBuffer {
    events: [BattleEvent; MAX_TURN_EVENTS],
    len: usize,
}

impl PartialEq for EventBuffer {
    fn eq(&self, other: &Self) -> bool {
        self.as_slice() == other.as_slice()
    }
}

impl Eq for EventBuffer {}

impl Default for EventBuffer {
    fn default() -> Self {
        Self::new()
    }
}

impl EventBuffer {
    pub const fn new() -> Self {
        Self {
            events: [BattleEvent {
                actor: 0,
                target: 0,
                tokugi_id: 0,
                outcome: ActionOutcome::SkippedDead,
                target_hp_after: 0,
            }; MAX_TURN_EVENTS],
            len: 0,
        }
    }

    pub fn clear(&mut self) {
        self.len = 0;
    }

    pub fn push(&mut self, event: BattleEvent) -> Result<(), SimError> {
        if self.len >= MAX_TURN_EVENTS {
            return Err(SimError::EventBufferFull {
                capacity: MAX_TURN_EVENTS,
            });
        }
        self.events[self.len] = event;
        self.len += 1;
        Ok(())
    }

    pub fn as_slice(&self) -> &[BattleEvent] {
        &self.events[..self.len]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TurnSummary {
    pub turn: u16,
    pub pre_digest: u64,
    pub post_digest: u64,
    pub prng_draws: u32,
    pub events_written: usize,
}
