use crate::error::{FormatError, read_u16_le};
use crate::tables::MagicTable;

pub const MSTR_PTN_MAGIC: [u8; 4] = *b"MPTN";
pub const TEAM_PLACES: usize = 3;
pub const TEAM_CANDIDATES: usize = 5;

const TABLE: &str = "MstrPtnTbl";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Candidate {
    pub sheet: u16,
    pub weight: u8,
    pub repeats: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DrawnTeam {
    sheets: [u16; TEAM_PLACES],
    len: u8,
}

impl DrawnTeam {
    pub fn new(chosen: &[u16]) -> Result<Self, FormatError> {
        let mut team = Self::default();
        let places = team
            .sheets
            .get_mut(..chosen.len())
            .ok_or(FormatError::TooManyRecords {
                table: "drawn team",
                count: chosen.len(),
                max: TEAM_PLACES,
            })?;
        places.copy_from_slice(chosen);
        team.len = u8::try_from(chosen.len()).unwrap_or(0);
        Ok(team)
    }

    pub fn sheets(&self) -> &[u16] {
        &self.sheets[..usize::from(self.len)]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TeamPattern<'a> {
    raw: &'a [u8],
}

impl<'a> TeamPattern<'a> {
    pub fn raw(&self) -> &'a [u8] {
        self.raw
    }

    pub fn id(&self) -> u16 {
        read_u16_le(self.raw, 24).unwrap_or(0)
    }

    pub fn size(&self) -> u8 {
        self.raw[0]
    }

    pub fn imposed(&self, place: usize) -> Option<usize> {
        let rank = *self.raw[1..=TEAM_PLACES].get(place)?;
        usize::try_from(rank.cast_signed()).ok()
    }

    pub fn candidate(&self, rank: usize) -> Option<Candidate> {
        Some(Candidate {
            weight: *self.raw[4..4 + TEAM_CANDIDATES].get(rank)?,
            repeats: self.raw[9 + rank] != 0,
            sheet: read_u16_le(self.raw, 14 + rank * 2).ok()?,
        })
    }

    pub fn draw(&self, mut random: impl FnMut() -> u32) -> DrawnTeam {
        let mut taken = [None; TEAM_PLACES];
        let mut team = DrawnTeam {
            len: self.size(),
            ..DrawnTeam::default()
        };
        for place in 0..usize::from(self.size()) {
            let rank = self
                .imposed(place)
                .or_else(|| self.pick(&taken, &mut random));
            taken[place] = rank;
            if let Some(candidate) = rank.and_then(|rank| self.candidate(rank)) {
                team.sheets[place] = candidate.sheet;
            }
        }
        team
    }

    fn pick(
        &self,
        taken: &[Option<usize>; TEAM_PLACES],
        random: &mut impl FnMut() -> u32,
    ) -> Option<usize> {
        let open = || {
            (0..TEAM_CANDIDATES).filter_map(|rank| {
                let candidate = self.candidate(rank)?;
                let free = candidate.repeats || !taken.contains(&Some(rank));
                free.then_some((rank, u32::from(candidate.weight)))
            })
        };
        let total: u32 = open().map(|(_, weight)| weight).sum();
        if total == 0 {
            return None;
        }
        let mut left = random() % total;
        for (rank, weight) in open() {
            if left < weight {
                return Some(rank);
            }
            left -= weight;
        }
        None
    }

    fn check(&self, record: usize) -> Result<(), FormatError> {
        let invalid = |field, value, max| {
            Err(FormatError::InvalidField {
                table: TABLE,
                record,
                field,
                value,
                max,
            })
        };
        if usize::from(self.size()) > TEAM_PLACES {
            return invalid("size", usize::from(self.size()), TEAM_PLACES);
        }
        let imposed = (0..TEAM_PLACES).filter_map(|place| self.imposed(place));
        match imposed.max() {
            Some(rank) if rank >= TEAM_CANDIDATES => {
                invalid("imposed rank", rank, TEAM_CANDIDATES - 1)
            }
            _ => Ok(()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MasterPatternTable<'a>(MagicTable<'a, 26>);

impl<'a> MasterPatternTable<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self, FormatError> {
        let table = Self(MagicTable::parse(data, MSTR_PTN_MAGIC, TABLE)?);
        for (record, pattern) in table.iter().enumerate() {
            pattern.check(record)?;
        }
        Ok(table)
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn get(&self, index: usize) -> Option<TeamPattern<'a>> {
        self.0.record(index).map(|raw| TeamPattern { raw })
    }

    pub fn iter(&self) -> impl Iterator<Item = TeamPattern<'a>> + use<'a> {
        self.0.iter().map(|raw| TeamPattern { raw })
    }

    pub fn find(&self, id: u16) -> Option<TeamPattern<'a>> {
        self.iter().find(|pattern| pattern.id() == id)
    }
}
