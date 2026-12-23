mod draw;
mod error;
mod music;
mod opponent;

use playdqmj1_formats::tables::master::{BattleMaster, BattleMasterTable, FieldMasterTable};
use playdqmj1_formats::tables::monster::{BattleEnemyTable, MonsterSpeciesTable};
use playdqmj1_formats::tables::pattern::{MasterPatternTable, TEAM_PLACES};

pub use draw::DrawnTeam;
pub use error::CastError;
pub use music::LINKED_BATTLE_MUSIC;
pub use opponent::{Gender, OpeningAilment, Opponent};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BattleKind {
    Encounter = 0x00,
    RovingMaster = 0x01,
    Arena = 0x10,
    MasterChallenge = 0x11,
    Boss = 0x20,
    MasterEvent = 0x21,
}

impl BattleKind {
    pub const fn has_master(self) -> bool {
        matches!(
            self,
            Self::RovingMaster | Self::MasterChallenge | Self::MasterEvent
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineUp<'a> {
    places: [Option<Opponent<'a>>; TEAM_PLACES],
    pub master: Option<BattleMaster<'a>>,
}

impl<'a> LineUp<'a> {
    pub fn opponents(&self) -> impl Iterator<Item = &Opponent<'a>> {
        self.places.iter().flatten()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BattleCast<'a> {
    pub species: MonsterSpeciesTable<'a>,
    pub enemies: BattleEnemyTable<'a>,
    pub field_masters: FieldMasterTable<'a>,
    pub battle_masters: BattleMasterTable<'a>,
    pub patterns: MasterPatternTable<'a>,
}

impl<'a> BattleCast<'a> {
    pub fn draw_team(
        &self,
        master: u8,
        random: impl FnMut() -> u32,
    ) -> Result<DrawnTeam, CastError> {
        let field = self.field_masters.get(usize::from(master));
        let id = field
            .ok_or_else(|| absent("FldMstrPrm", master))?
            .pattern_id();
        let pattern = self.patterns.find(id);
        let pattern = pattern.ok_or_else(|| absent("MstrPtnTbl", id))?;
        Ok(DrawnTeam::draw(&pattern, random))
    }

    pub fn line_up(
        &self,
        kind: BattleKind,
        master: u8,
        team: &DrawnTeam,
        forced: Option<Gender>,
        mut random: impl FnMut() -> u32,
    ) -> Result<LineUp<'a>, CastError> {
        let master = if kind.has_master() {
            let sheet = self.battle_masters.get(usize::from(master));
            Some(sheet.ok_or_else(|| absent("BtlMstrPrm", master))?)
        } else {
            None
        };
        let marks = master.map_or([0; TEAM_PLACES], |master| master.monster_marks());
        let mut order = [0; TEAM_PLACES];
        let order = &mut order[..team.sheets().len()];
        order.copy_from_slice(team.sheets());
        if let [chief, neighbour, _] = order {
            core::mem::swap(chief, neighbour);
        }
        let mut places = [None; TEAM_PLACES];
        for ((place, &sheet), mark) in places.iter_mut().zip(&*order).zip(marks) {
            *place = Some(self.opponent(kind, forced, sheet, mark, &mut random)?);
        }
        Ok(LineUp { places, master })
    }
}

fn absent(table: &'static str, number: impl Into<u16>) -> CastError {
    CastError::UnknownRecord {
        table,
        number: number.into(),
    }
}
