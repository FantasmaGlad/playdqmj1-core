use playdqmj1_sim::{LogEvent, Outline, Secret};

use crate::error::ProtoError;
use crate::sides::side_of;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShownEvent {
    Told(LogEvent),
    Outlined(Outline),
}

impl ShownEvent {
    pub fn of(event: LogEvent, viewer: u8) -> Option<Self> {
        let told = Self::Told(event);
        match event.secret_of() {
            None => Some(told),
            Some(Secret::Event { owner }) => (side_of(owner) == viewer).then_some(told),
            Some(Secret::Detail { owner, .. }) if side_of(owner) == viewer => Some(told),
            Some(Secret::Detail { outline, .. }) => Some(Self::Outlined(outline)),
        }
    }

    pub(crate) fn check_viewer(self, viewer: u8) -> Result<(), ProtoError> {
        let event = match self {
            Self::Told(event) => event,
            Self::Outlined(outline) => with_blank_detail(outline),
        };
        match event.secret_of() {
            Some(Secret::Event { owner: slot } | Secret::Detail { owner: slot, .. })
                if Self::of(event, viewer) != Some(self) =>
            {
                Err(ProtoError::HiddenEvent { slot })
            }
            _ => Ok(()),
        }
    }
}

const fn with_blank_detail(outline: Outline) -> LogEvent {
    match outline {
        Outline::Healed { target, source } => LogEvent::Healed {
            target,
            amount: 0,
            source,
        },
        Outline::MpRestored { target, source } => LogEvent::MpChanged {
            target,
            delta: 0,
            source,
        },
        Outline::ItemUsed { actor, item_id } => LogEvent::ItemUsed {
            actor,
            item_id,
            consumed: false,
        },
    }
}
