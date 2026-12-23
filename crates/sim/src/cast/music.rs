use crate::cast::{BattleKind, DrawnTeam};

pub const LINKED_BATTLE_MUSIC: u16 = 56;

const WILD_MUSIC: u16 = 40;
const BOSS_MUSIC: u16 = 41;
const FINAL_BOSS_MUSIC: u16 = 46;
const MASTER_MUSIC: u16 = 56;
const FINAL_BOSS_SHEETS: [u16; 2] = [1, 779];

impl BattleKind {
    pub fn music(self, team: &DrawnTeam) -> u16 {
        let is_final = |sheet| FINAL_BOSS_SHEETS.contains(sheet);
        match self {
            Self::Encounter | Self::Arena => WILD_MUSIC,
            Self::RovingMaster | Self::MasterChallenge | Self::MasterEvent => MASTER_MUSIC,
            Self::Boss if team.sheets().iter().any(is_final) => FINAL_BOSS_MUSIC,
            Self::Boss => BOSS_MUSIC,
        }
    }
}
