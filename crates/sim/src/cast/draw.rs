use playdqmj1_formats::tables::pattern::{TEAM_CANDIDATES, TEAM_PLACES, TeamPattern};

use crate::cast::CastError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DrawnTeam {
    sheets: [u16; TEAM_PLACES],
    len: u8,
}

impl DrawnTeam {
    pub fn new(chosen: &[u16]) -> Result<Self, CastError> {
        let mut team = Self::default();
        let places = team.sheets.get_mut(..chosen.len());
        let crowded = CastError::TooManyMonsters {
            count: chosen.len(),
        };
        places.ok_or(crowded)?.copy_from_slice(chosen);
        team.len = u8::try_from(chosen.len()).map_err(|_| crowded)?;
        Ok(team)
    }

    pub fn draw(pattern: &TeamPattern<'_>, mut random: impl FnMut() -> u32) -> Self {
        let mut taken = [None; TEAM_PLACES];
        let mut team = Self {
            len: pattern.size(),
            ..Self::default()
        };
        for place in 0..usize::from(pattern.size()) {
            let rank = pattern
                .imposed(place)
                .or_else(|| pick(pattern, &taken, &mut random));
            taken[place] = rank;
            if let Some(candidate) = rank.and_then(|rank| pattern.candidate(rank)) {
                team.sheets[place] = candidate.sheet;
            }
        }
        team
    }

    pub fn sheets(&self) -> &[u16] {
        &self.sheets[..usize::from(self.len)]
    }
}

fn pick(
    pattern: &TeamPattern<'_>,
    taken: &[Option<usize>; TEAM_PLACES],
    random: &mut impl FnMut() -> u32,
) -> Option<usize> {
    let open = || {
        (0..TEAM_CANDIDATES).filter_map(|rank| {
            let candidate = pattern.candidate(rank)?;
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
