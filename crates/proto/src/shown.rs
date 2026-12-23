use playdqmj1_sim::{ChangeSource, LogEvent, Secret};

use crate::error::ProtoError;
use crate::sides::side_of;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShownEvent {
    Told(LogEvent),
    Healed { target: u8, source: ChangeSource },
    MpRestored { target: u8, source: ChangeSource },
    ItemUsed { actor: u8, item_id: u8 },
}

impl ShownEvent {
    pub fn of(event: LogEvent, viewer: u8) -> Option<Self> {
        match event.secret_of() {
            Some(Secret::Event { owner }) if side_of(owner) != viewer => None,
            Some(Secret::Detail { owner }) if side_of(owner) != viewer => {
                Some(Self::outline(event))
            }
            _ => Some(Self::Told(event)),
        }
    }

    pub(crate) fn check_viewer(self, viewer: u8) -> Result<(), ProtoError> {
        let event = self.with_blank_detail();
        match event.secret_of() {
            Some(Secret::Event { owner: slot } | Secret::Detail { owner: slot })
                if Self::of(event, viewer) != Some(self) =>
            {
                Err(ProtoError::HiddenEvent { slot })
            }
            _ => Ok(()),
        }
    }

    const fn outline(event: LogEvent) -> Self {
        match event {
            LogEvent::Healed { target, source, .. } => Self::Healed { target, source },
            LogEvent::MpChanged { target, source, .. } => Self::MpRestored { target, source },
            LogEvent::ItemUsed { actor, item_id, .. } => Self::ItemUsed { actor, item_id },
            other => Self::Told(other),
        }
    }

    const fn with_blank_detail(self) -> LogEvent {
        match self {
            Self::Told(event) => event,
            Self::Healed { target, source } => LogEvent::Healed {
                target,
                amount: 0,
                source,
            },
            Self::MpRestored { target, source } => LogEvent::MpChanged {
                target,
                delta: 0,
                source,
            },
            Self::ItemUsed { actor, item_id } => LogEvent::ItemUsed {
                actor,
                item_id,
                consumed: false,
            },
        }
    }
}
