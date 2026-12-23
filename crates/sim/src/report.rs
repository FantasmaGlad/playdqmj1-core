use crate::coded::coded_enum;
use crate::effects::Effect;
use crate::error::SimError;
use crate::events::ActionKind;
use crate::state::StatKind;
use crate::teams::BattleWinner;

pub const MAX_LOG_EVENTS: usize = 640;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BattleOrder {
    pub actor: u8,
    pub target: u8,
    pub kind: ActionKind,
}

coded_enum! {
    LostCause {
        Paralysis,
        Sleep,
        Confusion,
        Pinned,
        Stun,
        NotEnoughMp,
        SpellSeal,
        DanceSeal,
        BreathSeal,
        SideSeal,
    }
}

coded_enum! {
    MissCause {
        Evaded,
        Blindness,
        Immune,
        Failed,
        NoEffect,
        Warded,
        Shrouded,
    }
}

coded_enum! {
    ChangeSource {
        Action,
        Reflection,
        Riposte,
        Recoil,
        Absorption,
        Poison,
        Envenom,
        Regeneration,
        Trait,
        Cost,
    }
}

coded_enum! {
    LossCause {
        Expired,
        Hit,
        Cured,
        Dispelled,
        Replaced,
        Consumed,
        TurnEnd,
    }
}

coded_enum! {
    SideEffect {
        Headwind,
        Interceptor,
        Seal,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogEvent {
    ActionStarted {
        actor: u8,
        target: u8,
        kind: ActionKind,
    },
    ActionLost {
        actor: u8,
        cause: LostCause,
    },
    Damaged {
        target: u8,
        amount: u16,
        source: ChangeSource,
        critical: bool,
    },
    Missed {
        target: u8,
        cause: MissCause,
    },
    Healed {
        target: u8,
        amount: u16,
        source: ChangeSource,
    },
    MpChanged {
        target: u8,
        delta: i16,
        source: ChangeSource,
    },
    Reflected {
        from: u8,
        onto: u8,
    },
    EffectGained {
        target: u8,
        effect: Effect,
        level: u8,
    },
    EffectLost {
        target: u8,
        effect: Effect,
        cause: LossCause,
    },
    StageChanged {
        target: u8,
        stat: StatKind,
        level: i8,
    },
    TensionChanged {
        target: u8,
        stage: u8,
    },
    SideEffectChanged {
        side: u8,
        effect: SideEffect,
        active: bool,
    },
    ItemUsed {
        actor: u8,
        item_id: u8,
        consumed: bool,
    },
    ScoutAttempted {
        target: u8,
        chance_bp: u16,
        succeeded: bool,
    },
    Fainted {
        target: u8,
    },
    Revived {
        target: u8,
    },
    Left {
        target: u8,
    },
    TurnEnded {
        turn: u16,
    },
    BattleEnded {
        winner: BattleWinner,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outline {
    Healed { target: u8, source: ChangeSource },
    MpRestored { target: u8, source: ChangeSource },
    ItemUsed { actor: u8, item_id: u8 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Secret {
    Event { owner: u8 },
    Detail { owner: u8, outline: Outline },
}

impl LogEvent {
    pub const fn secret_of(self) -> Option<Secret> {
        let (owner, outline) = match self {
            Self::MpChanged {
                target,
                source: ChangeSource::Cost | ChangeSource::Trait,
                ..
            } => return Some(Secret::Event { owner: target }),
            Self::MpChanged {
                target,
                delta: 0..,
                source,
            } => (target, Outline::MpRestored { target, source }),
            Self::Healed { target, source, .. } => (target, Outline::Healed { target, source }),
            Self::ItemUsed { actor, item_id, .. } => (actor, Outline::ItemUsed { actor, item_id }),
            Self::ActionStarted { .. }
            | Self::ActionLost { .. }
            | Self::Damaged { .. }
            | Self::Missed { .. }
            | Self::MpChanged { delta: ..0, .. }
            | Self::Reflected { .. }
            | Self::EffectGained { .. }
            | Self::EffectLost { .. }
            | Self::StageChanged { .. }
            | Self::TensionChanged { .. }
            | Self::SideEffectChanged { .. }
            | Self::ScoutAttempted { .. }
            | Self::Fainted { .. }
            | Self::Revived { .. }
            | Self::Left { .. }
            | Self::TurnEnded { .. }
            | Self::BattleEnded { .. } => return None,
        };
        Some(Secret::Detail { owner, outline })
    }
}

#[derive(Debug, Clone)]
pub struct BattleLog {
    events: [LogEvent; MAX_LOG_EVENTS],
    len: usize,
}

impl Default for BattleLog {
    fn default() -> Self {
        Self::new()
    }
}

impl PartialEq for BattleLog {
    fn eq(&self, other: &Self) -> bool {
        self.as_slice() == other.as_slice()
    }
}

impl Eq for BattleLog {}

impl BattleLog {
    pub const fn new() -> Self {
        Self {
            events: [LogEvent::TurnEnded { turn: 0 }; MAX_LOG_EVENTS],
            len: 0,
        }
    }

    pub const fn clear(&mut self) {
        self.len = 0;
    }

    pub fn push(&mut self, event: LogEvent) -> Result<(), SimError> {
        let slot = self
            .events
            .get_mut(self.len)
            .ok_or(SimError::EventBufferFull {
                capacity: MAX_LOG_EVENTS,
            })?;
        *slot = event;
        self.len += 1;
        Ok(())
    }

    pub fn as_slice(&self) -> &[LogEvent] {
        &self.events[..self.len]
    }
}
