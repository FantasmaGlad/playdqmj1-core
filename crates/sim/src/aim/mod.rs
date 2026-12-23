mod keys;
mod plan;
mod ranking;
mod routines;
mod search;

use playdqmj1_formats::tables::ai::AiTables;

use crate::effects::Effect;
use crate::engine::{Engine, Slots};
use crate::error::SimError;
use crate::fighter::Fighter;
use crate::skill::{Skill, TargetSide};
use crate::state::{MAX_SLOTS, side_of};
use plan::{Camp, Plan};
use routines::ROUTINE_COUNT;

const WITS: usize = 5;
const INSTINCTS: usize = 3;
pub(crate) const MAX_INSTINCT: u8 = 2;
const WIT_BOUNDS: [u16; 4] = [20, 300, 690, 850];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Aims<'a> {
    by_wit: &'a [u8],
    by_instinct: &'a [u8],
}

impl<'a> Aims<'a> {
    pub fn new(tables: &AiTables<'a>) -> Result<Self, SimError> {
        let aims = Self {
            by_wit: tables.target_ally,
            by_instinct: tables.target_enemy,
        };
        for (name, table, columns) in [
            ("AI_TargetSelectAllyTbl", aims.by_wit, WITS),
            ("AI_TargetSelectEnemyTbl", aims.by_instinct, INSTINCTS),
        ] {
            let known = |routine: &u8| *routine < ROUTINE_COUNT;
            if let Some(unknown) = table.iter().position(|routine| !known(routine)) {
                let rows = unknown / columns;
                return Err(SimError::IncompleteCatalog { name, rows });
            }
        }
        Ok(aims)
    }

    fn routine(&self, tokugi_id: u8, columns: usize, column: u8) -> Option<u8> {
        let table = if columns == WITS {
            self.by_wit
        } else {
            self.by_instinct
        };
        table
            .get(usize::from(tokugi_id) * columns + usize::from(column))
            .copied()
    }
}

pub(crate) fn wit(wisdom: u16) -> u8 {
    WIT_BOUNDS
        .iter()
        .zip(0u8..)
        .find(|(bound, _)| wisdom <= **bound)
        .map_or(4, |(_, level)| level)
}

fn first_or(slots: Slots, fallback: u8) -> u8 {
    slots.iter().next().unwrap_or(fallback)
}

impl Engine<'_, '_> {
    pub fn pick_target(&mut self, slot: u8, skill: &Skill) -> Result<u8, SimError> {
        let (columns, column) = if self.uses_enemy_column(slot) {
            (INSTINCTS, self.fighter(slot).scripted.instinct())
        } else {
            (WITS, wit(self.fighter(slot).base.wisdom))
        };
        let tokugi_id = skill.id;
        let aims = self.rules.aims();
        let routine = aims
            .routine(tokugi_id, columns, column)
            .ok_or(SimError::InvalidTokugi { tokugi_id })?;
        let plan = match routines::swung(routine) {
            Some(_) if self.wields_group_weapon(slot) => Plan::FirstUp(Camp::Foes),
            Some(plain) => routines::plan(plain),
            None => routines::plan(routine),
        };
        let found = self.follow(slot, skill, &plan)?;
        Ok(found.unwrap_or_else(|| self.aimed_at_nobody(slot, skill)))
    }

    fn follow(&mut self, slot: u8, skill: &Skill, plan: &Plan) -> Result<Option<u8>, SimError> {
        let allies = self.camp(slot, Camp::Allies);
        Ok(Some(match *plan {
            Plan::Itself => slot,
            Plan::FirstUp(camp) => first_or(self.camp(slot, camp), slot),
            Plan::FirstPresent => first_or(self.present_allies(slot), slot),
            Plan::FirstOtherPresent => {
                let others = self.filtered(self.present_allies(slot), |id, _| id != slot);
                first_or(others, slot)
            }
            Plan::AnyoneElse => {
                let mut everyone = Slots::default();
                for id in (0u8..).take(MAX_SLOTS) {
                    if self.is_up(id) && id != slot {
                        everyone.push(id);
                    }
                }
                self.random_or(everyone, slot)
            }
            Plan::RandomUp(camp) => self.random_or(self.camp(slot, camp), slot),
            Plan::RandomFallen => self.random_or(self.camp(slot, Camp::Fallen), slot),
            Plan::RandomPoisoned => {
                let sick = self.filtered(allies, |_, ally| ally.has(Effect::Poison));
                self.random_or(sick, slot)
            }
            Plan::Hurtable => self.hurtable(slot, skill)?,
            Plan::Unruled => self.by_side(slot, skill),
            Plan::Weakest { exposed } => self.weakest(slot, skill, exposed)?,
            Plan::Doomed => self.doomed(slot, skill),
            Plan::Nurse(nursing) => return Ok(self.most_wounded(allies, nursing)),
            Plan::Mana(thirst) => self.thirstiest(slot, thirst)?,
            Plan::Poisoned { share_first } => self.most_poisoned(allies, share_first),
            Plan::Search(ref search) => return self.search(slot, skill, search),
        }))
    }

    fn aimed_at_nobody(&self, slot: u8, skill: &Skill) -> u8 {
        let camp = if skill.aim == TargetSide::Ally {
            Camp::Allies
        } else {
            Camp::Foes
        };
        first_or(self.camp(slot, camp), slot)
    }

    fn by_side(&mut self, slot: u8, skill: &Skill) -> u8 {
        let camp = match skill.aim {
            TargetSide::Own => return slot,
            TargetSide::Ally => Camp::Allies,
            TargetSide::Foe | TargetSide::Either => Camp::Foes,
        };
        let members = self.camp(slot, camp);
        if skill.spread || skill.aim == TargetSide::Either {
            first_or(members, slot)
        } else {
            self.random_or(members, slot)
        }
    }

    fn present_allies(&self, slot: u8) -> Slots {
        self.filtered(self.side_members(side_of(slot)), |_, fighter| {
            fighter.is_up() || fighter.is_down()
        })
    }

    fn filtered(&self, slots: Slots, keep: impl Fn(u8, &Fighter) -> bool) -> Slots {
        let mut kept = Slots::default();
        for slot in slots.iter() {
            if keep(slot, self.fighter(slot)) {
                kept.push(slot);
            }
        }
        kept
    }

    fn random_or(&mut self, slots: Slots, fallback: u8) -> u8 {
        let choices = slots.as_slice();
        let count = u32::try_from(choices.len()).unwrap_or(1).max(1);
        let pick = usize::try_from(self.roll(count)).unwrap_or(0);
        choices.get(pick).copied().unwrap_or(fallback)
    }
}
