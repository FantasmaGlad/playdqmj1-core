use core::fmt;

use crate::state::MAX_TEAM_SIZE;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RosterError {
    pub table: &'static str,
    pub row: usize,
}

impl fmt::Display for RosterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self { table, row } = self;
        write!(f, "{table} row {row} holds a value outside the game rules")
    }
}

impl core::error::Error for RosterError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MemberFault {
    Species,
    Synthesis,
    Level,
    Groups,
    Points,
    Origin,
    Traits,
    Weapon,
    Stats,
}

impl fmt::Display for MemberFault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Species => "species cannot be owned",
            Self::Synthesis => "synthesis value out of range",
            Self::Level => "level above the limit of the synthesis value",
            Self::Groups => "skill groups missing, repeated, undefined or not packed",
            Self::Points => "skill points above the maximum of their group",
            Self::Origin => "no recruit of this species has this level or these skill groups",
            Self::Traits => "traits do not follow from the species and the skill groups",
            Self::Weapon => "weapon does not suit the species or the traits",
            Self::Stats => "stats outside the range of the species at this level",
        })
    }
}

impl core::error::Error for MemberFault {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TeamRefusal {
    Size { count: usize },
    Items,
    Member { index: u8, fault: MemberFault },
}

impl fmt::Display for TeamRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Size { count } => {
                write!(f, "team of {count} monsters, expected 1 to {MAX_TEAM_SIZE}")
            }
            Self::Items => f.write_str("items are not allowed"),
            Self::Member { index, fault } => write!(f, "monster {index}: {fault}"),
        }
    }
}

impl core::error::Error for TeamRefusal {}
