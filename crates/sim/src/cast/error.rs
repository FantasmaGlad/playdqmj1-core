use core::fmt;

use playdqmj1_formats::tables::pattern::TEAM_PLACES;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CastError {
    UnknownRecord { table: &'static str, number: u16 },
    UnknownAilmentOdds { sheet: u16, rank: u8 },
    TooManyMonsters { count: usize },
}

impl fmt::Display for CastError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownRecord { table, number } => {
                write!(f, "{table} holds no usable record {number}")
            }
            Self::UnknownAilmentOdds { sheet, rank } => {
                write!(f, "sheet {sheet} opens with unknown ailment odds {rank}")
            }
            Self::TooManyMonsters { count } => {
                write!(f, "a team of {count} monsters exceeds {TEAM_PLACES} places")
            }
        }
    }
}

impl core::error::Error for CastError {}
