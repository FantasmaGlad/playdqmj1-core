use crate::effects::Effect;
use crate::engine::Engine;
use crate::skill::Skill;

const FIRM: [[u32; 5]; 8] = [
    [100, 100, 80, 65, 50],
    [100, 80, 65, 50, 35],
    [80, 65, 50, 35, 20],
    [65, 50, 35, 20, 5],
    [50, 35, 25, 15, 5],
    [35, 20, 15, 10, 5],
    [20, 0, 0, 0, 0],
    [50, 50, 50, 50, 50],
];
const HOPELESS_TIER: u8 = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Lasting {
    thresholds: [u32; 3],
    minimum: u8,
}

impl Lasting {
    pub const BRIEF: Self = Self::new([1, 3, 5], 1);
    pub const DROWSY: Self = Self::new([3, 5, 7], 1);
    pub const NUMB: Self = Self::new([5, 6, 7], 1);
    pub const LONG: Self = Self::new([5, 6, 7], 3);

    const fn new(thresholds: [u32; 3], minimum: u8) -> Self {
        Self {
            thresholds,
            minimum,
        }
    }
}

fn chance_row(category: u8, shift: usize) -> Option<&'static [u32; 5]> {
    let rows = match category {
        1 => [1, 0, 0],
        2 => [2, 1, 0],
        3 => [3, 2, 1],
        4 => [4, 3, 2],
        9 => [5, 4, 3],
        10 => [6, 5, 4],
        11 => [7, 6, 5],
        12 => [7, 7, 6],
        _ => return None,
    };
    FIRM.get(rows[shift])
}

impl Engine<'_, '_> {
    pub fn resistance_shift(&self, slot: u8) -> usize {
        usize::from(!self.has(slot, Effect::FortifiedResistance))
            + usize::from(self.has(slot, Effect::WeakenedResistance))
    }

    pub fn category(&self, skill: &Skill, target: u8) -> u8 {
        if self.uses_enemy_column(target) {
            skill.enemy_category
        } else {
            skill.category
        }
    }

    pub fn succeeds(&mut self, skill: &Skill, target: u8) -> bool {
        self.succeeds_aimed(skill, target, target)
    }

    pub fn succeeds_aimed(&mut self, skill: &Skill, target: u8, aimed: u8) -> bool {
        let shift = self.resistance_shift(target);
        let Some(row) = chance_row(self.category(skill, aimed), shift) else {
            return false;
        };
        let tier = self.fighter(target).resistance(skill.element);
        if tier > HOPELESS_TIER {
            return false;
        }
        let chance = row.get(usize::from(tier)).copied().unwrap_or(0);
        self.roll(100) < chance
    }

    pub fn lasting(&mut self, kind: Lasting) -> u8 {
        let roll = self.draw() & 7;
        kind.thresholds
            .iter()
            .zip(kind.minimum..)
            .find(|(threshold, _)| roll < **threshold)
            .map_or(kind.minimum + 3, |(_, turns)| turns)
    }
}
