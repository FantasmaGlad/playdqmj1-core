use crate::error::SimError;
use crate::fighter::{Fighter, MAX_ATTRIBUTE};
use crate::prng::BattlePrng;
use crate::spec::{FighterSpec, TeamSpec};
use crate::state::{BattleMode, BattleState, MAX_SLOTS, MAX_TEAM_SIZE, SIDE_SLOTS, Side, Trail};

pub const MAX_LEVEL: u8 = 99;
pub const MAX_VITALITY: u16 = 9_999;
const MAX_RESISTANCE: u8 = 7;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BattleWinner {
    Side(u8),
    Draw,
}

fn is_valid(spec: &FighterSpec) -> bool {
    let attributes = [spec.attack, spec.defense, spec.agility, spec.wisdom];
    (1..=MAX_LEVEL).contains(&spec.level)
        && (1..=MAX_VITALITY).contains(&spec.max_hp)
        && spec.max_mp <= MAX_VITALITY
        && attributes.iter().all(|&value| value <= MAX_ATTRIBUTE)
        && spec.resistances.iter().all(|&tier| tier <= MAX_RESISTANCE)
}

fn fill_side(slots: &mut [Fighter], team: &TeamSpec<'_>, side: u8) -> Result<Side, SimError> {
    let count = team.fighters.len();
    if count == 0 || count > MAX_TEAM_SIZE {
        return Err(SimError::InvalidTeamSize {
            side,
            count,
            max: MAX_TEAM_SIZE,
        });
    }
    for (member, (slot, spec)) in (0u8..).zip(slots.iter_mut().zip(team.fighters)) {
        if !is_valid(spec) {
            return Err(SimError::InvalidFighter { side, member });
        }
        *slot = Fighter::new(spec);
    }
    Ok(Side {
        items: team.items,
        ..Side::default()
    })
}

impl BattleState {
    pub fn start(
        mode: BattleMode,
        prng: BattlePrng,
        teams: [TeamSpec<'_>; 2],
    ) -> Result<Self, SimError> {
        let mut fighters = [Fighter::default(); MAX_SLOTS];
        let (first, second) = fighters.split_at_mut(SIDE_SLOTS);
        let sides = [
            fill_side(first, &teams[0], 0)?,
            fill_side(second, &teams[1], 1)?,
        ];
        Ok(Self {
            mode,
            turn: 0,
            prng,
            fighters,
            sides,
            trail: Trail::default(),
        })
    }

    pub fn winner(&self) -> Option<BattleWinner> {
        let (first, second) = self.fighters.split_at(SIDE_SLOTS);
        let standing = |side: &[Fighter]| side.iter().any(Fighter::is_up);
        match (standing(first), standing(second)) {
            (true, true) => None,
            (true, false) => Some(BattleWinner::Side(0)),
            (false, true) => Some(BattleWinner::Side(1)),
            (false, false) if self.mode.is_solo() => Some(BattleWinner::Side(1)),
            (false, false) => Some(BattleWinner::Draw),
        }
    }
}
