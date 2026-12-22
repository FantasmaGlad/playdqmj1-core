use crate::engine::Engine;
use crate::error::SimError;
use crate::skill::Flags;
use crate::spec::Traits;
use crate::state::MAX_SLOTS;

const ITEM_SCORES: [i32; 2] = [9_999, 9_990];
const ORDINARY_PACE: i32 = 1_000;
const FIRST_PACE: i32 = 2_000;
const LAST_PACE: i32 = 10;
const PRIORITY_BONUS: i32 = 3_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Entry {
    pub slot: u8,
    pub score: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Lineup {
    entries: [Entry; MAX_SLOTS],
    len: usize,
}

impl Lineup {
    pub fn push(&mut self, slot: u8, score: i32) {
        if let Some(entry) = self.entries.get_mut(self.len) {
            *entry = Entry { slot, score };
            self.len += 1;
        }
    }

    pub fn as_slice(&self) -> &[Entry] {
        &self.entries[..self.len]
    }
}

const fn skill_bonus(skill_id: u8) -> Option<i32> {
    match skill_id {
        193 => Some(7_000),
        69 => Some(6_000),
        147 => Some(5_000),
        149 | 218 => Some(4_000),
        _ => None,
    }
}

pub(crate) const fn item_score(side: usize) -> i32 {
    ITEM_SCORES[side & 1]
}

impl Engine<'_, '_> {
    pub fn initiative_score(&mut self, slot: u8, skill_id: u8) -> Result<i32, SimError> {
        let share = self.roll_i32(51) + 50;
        let skill = self.rules.skill(skill_id)?;
        let fighter = self.fighter(slot);
        let base = i32::from(fighter.current.agility) * share / 100;
        let bonus = skill_bonus(skill_id).unwrap_or(if skill.has(Flags::PRIORITY) {
            PRIORITY_BONUS
        } else {
            0
        });
        let pace = if fighter.traits.has(Traits::ACTS_FIRST) {
            FIRST_PACE
        } else if fighter.traits.has(Traits::ACTS_LAST) {
            LAST_PACE
        } else {
            ORDINARY_PACE
        };
        Ok(base + bonus + pace)
    }

    pub fn sort_lineup(&mut self, lineup: &mut Lineup) {
        let count = lineup.len;
        for i in 0..count {
            for j in i..count {
                let (first, second) = (lineup.entries[i].score, lineup.entries[j].score);
                if first < second || (first == second && self.draw() & 1 == 1) {
                    lineup.entries.swap(i, j);
                }
            }
        }
    }
}
