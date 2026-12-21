use core::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SimError {
    InvalidSlot {
        slot: u8,
    },
    InactiveSlot {
        slot: u8,
    },
    InvalidTokugi {
        tokugi_id: u8,
    },
    InvalidItem {
        item_id: u8,
    },
    MissingCatalog {
        name: &'static str,
    },
    UnsupportedFormula {
        tokugi_id: u8,
        formula: u8,
    },
    UnsupportedItem {
        item_id: u8,
        formula: u8,
    },
    InsufficientMp {
        slot: u8,
        required: u16,
        available: u16,
    },
    InvalidTeamSize {
        side: u8,
        count: usize,
        max: usize,
    },
    TooManyActions {
        count: usize,
        max: usize,
    },
    DuplicateActor {
        slot: u8,
    },
    EventBufferFull {
        capacity: usize,
    },
}

impl fmt::Display for SimError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::InvalidSlot { slot } => write!(f, "invalid combatant slot {slot}"),
            Self::InactiveSlot { slot } => write!(f, "inactive combatant slot {slot}"),
            Self::InvalidTokugi { tokugi_id } => write!(f, "unknown tokugi id {tokugi_id}"),
            Self::InvalidItem { item_id } => write!(f, "unknown item id {item_id}"),
            Self::MissingCatalog { name } => write!(f, "missing battle catalog {name}"),
            Self::UnsupportedFormula { tokugi_id, formula } => {
                write!(f, "unsupported formula {formula} for tokugi {tokugi_id}")
            }
            Self::UnsupportedItem { item_id, formula } => {
                write!(f, "unsupported formula {formula} for item {item_id}")
            }
            Self::InsufficientMp {
                slot,
                required,
                available,
            } => write!(
                f,
                "slot {slot} lacks mp: required {required}, available {available}"
            ),
            Self::InvalidTeamSize { side, count, max } => {
                write!(
                    f,
                    "side {side} fields {count} combatants, expected 1 to {max}"
                )
            }
            Self::TooManyActions { count, max } => {
                write!(f, "turn holds {count} actions, at most {max} allowed")
            }
            Self::DuplicateActor { slot } => {
                write!(f, "slot {slot} acts more than once in the turn")
            }
            Self::EventBufferFull { capacity } => {
                write!(f, "turn event buffer exceeded capacity {capacity}")
            }
        }
    }
}

impl core::error::Error for SimError {}
