use crate::error::SimError;
use crate::prng::BattlePrng;
use crate::state::{BattleMode, BattleState, Combatant, CombatantFlags, MAX_SLOTS};

pub const SIDE_SLOTS: usize = MAX_SLOTS / 2;
const ENEMY_SIDE_BIT: u8 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BattleWinner {
    Side(u8),
    Draw,
}

fn fill_side(slots: &mut [Combatant], team: &[Combatant], side: u8) -> Result<(), SimError> {
    if team.is_empty() || team.len() > slots.len() {
        return Err(SimError::InvalidTeamSize {
            side,
            count: team.len(),
            max: slots.len(),
        });
    }
    for (slot, member) in slots.iter_mut().zip(team) {
        *slot = *member;
        slot.side = side;
        slot.flags.set(CombatantFlags::ACTIVE, true);
    }
    Ok(())
}

impl BattleState {
    pub fn from_teams(
        mode: BattleMode,
        prng: BattlePrng,
        teams: [&[Combatant]; 2],
    ) -> Result<Self, SimError> {
        let mut state = Self {
            mode,
            enemy_side_bit: ENEMY_SIDE_BIT,
            prng,
            ..Self::default()
        };
        let (first, second) = state.combatants.split_at_mut(SIDE_SLOTS);
        fill_side(first, teams[0], 0)?;
        fill_side(second, teams[1], 1)?;
        Ok(state)
    }

    pub fn winner(&self) -> Option<BattleWinner> {
        let (first, second) = self.combatants.split_at(SIDE_SLOTS);
        let standing = |side: &[Combatant]| side.iter().any(Combatant::is_alive);
        match (standing(first), standing(second)) {
            (true, true) => None,
            (true, false) => Some(BattleWinner::Side(0)),
            (false, true) => Some(BattleWinner::Side(1)),
            (false, false) => Some(BattleWinner::Draw),
        }
    }
}
