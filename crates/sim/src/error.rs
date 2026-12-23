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
    IncompleteCatalog {
        name: &'static str,
        rows: usize,
    },
    BattleOver,
    InvalidSide {
        side: u8,
    },
    OtherSide {
        slot: u8,
    },
    FallenActor {
        slot: u8,
    },
    InvalidTarget {
        slot: u8,
    },
    NotAnItemSlot {
        slot: u8,
    },
    UnknownSkill {
        slot: u8,
        tokugi_id: u8,
    },
    UnsupportedInSolo {
        tokugi_id: u8,
    },
    ScriptedFighter {
        slot: u8,
    },
    InvalidMind {
        slot: u8,
    },
    ItemUnavailable {
        item_id: u8,
    },
    InvalidFighter {
        side: u8,
        member: u8,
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
    MissingOrder {
        slot: u8,
    },
    EventBufferFull {
        capacity: usize,
    },
    InvalidEffects,
    InvalidStages,
    InvalidSkills,
    InvalidInventory,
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
            Self::IncompleteCatalog { name, rows } => {
                write!(
                    f,
                    "row {rows} of battle catalog {name} is missing or unknown"
                )
            }
            Self::BattleOver => f.write_str("the battle is already over"),
            Self::InvalidSide { side } => write!(f, "no such side {side}"),
            Self::OtherSide { slot } => write!(f, "slot {slot} belongs to the other side"),
            Self::FallenActor { slot } => write!(f, "slot {slot} has fallen and cannot act"),
            Self::InvalidTarget { slot } => write!(f, "slot {slot} cannot be targeted this way"),
            Self::NotAnItemSlot { slot } => write!(f, "slot {slot} cannot use items"),
            Self::UnknownSkill { slot, tokugi_id } => {
                write!(f, "slot {slot} does not know tokugi {tokugi_id}")
            }
            Self::UnsupportedInSolo { tokugi_id } => {
                write!(f, "tokugi {tokugi_id} steals in solo battles")
            }
            Self::ScriptedFighter { slot } => {
                write!(f, "slot {slot} follows a scripted action pattern")
            }
            Self::InvalidMind { slot } => write!(f, "slot {slot} has no such tactic or instinct"),
            Self::ItemUnavailable { item_id } => write!(f, "item {item_id} is out of stock"),
            Self::InvalidFighter { side, member } => {
                write!(f, "member {member} of side {side} is out of range")
            }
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
            Self::MissingOrder { slot } => write!(f, "slot {slot} stands without an order"),
            Self::EventBufferFull { capacity } => {
                write!(f, "turn event buffer exceeded capacity {capacity}")
            }
            Self::InvalidEffects => f.write_str("effect level or counter out of range"),
            Self::InvalidStages => f.write_str("stat stage or counter out of range"),
            Self::InvalidSkills => f.write_str("skill list too long, unsorted or repeated"),
            Self::InvalidInventory => f.write_str("item stacks too many, unsorted or empty"),
        }
    }
}

impl core::error::Error for SimError {}
