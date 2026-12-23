use playdqmj1_formats::tables::ai::{AI_PATTERN_RULES, AI_RULE_TERMINATOR};
use playdqmj1_sim::{AiMind, BattleState, supports_ai_condition};

use super::Scene;
use super::catalog::{RELUCTANT, SET_APART, SKILLS};

pub const CLASSES: u8 = 7;
const CONDITIONS: u16 = 320;
const RULE_SIZE: usize = 6;
const NEVER_ENOUGH: i16 = -30_000;
const MEMBERS: [u8; 6] = [0, 1, 2, 4, 5, 6];

pub struct Judgement {
    pub slot: u8,
    pub mind: AiMind,
    pub skills: Vec<u8>,
}

pub fn action_classes() -> Vec<u8> {
    (0..=u8::MAX).map(|id| id % CLASSES).collect()
}

pub fn corrections() -> Vec<u8> {
    let value = |id: i16, tactic: i16| {
        if id == i16::from(RELUCTANT) {
            NEVER_ENOUGH
        } else {
            (id * 37 + tactic * 11) % 60
        }
    };
    (0..256)
        .flat_map(|id| (0..4).flat_map(move |tactic| value(id, tactic).to_le_bytes()))
        .collect()
}

pub fn patterns() -> Vec<u8> {
    let known: Vec<u16> = (0..CONDITIONS)
        .filter(|&id| supports_ai_condition(id))
        .collect();
    let mut table = Vec::new();
    for class in known.chunks(AI_PATTERN_RULES - 1) {
        let start = table.len();
        for &id in class {
            let weight = id.wrapping_mul(29) % 211 + 1;
            table.extend(id.to_le_bytes());
            table.extend(weight.to_le_bytes());
            table.extend(0i16.to_le_bytes());
        }
        while table.len() < start + AI_PATTERN_RULES * RULE_SIZE {
            table.extend(AI_RULE_TERMINATOR.to_le_bytes());
            table.extend([0; 4]);
        }
    }
    table
}

pub fn judgement(scene: &Scene, turn: usize, state: &BattleState) -> Option<Judgement> {
    if !scene.judged || state.winner().is_some() {
        return None;
    }
    let up = |slot: &u8| state.foe_view(*slot).is_some_and(|view| view.alive);
    let standing: Vec<u8> = MEMBERS.into_iter().filter(up).collect();
    let slot = *standing.get(turn % standing.len().max(1))?;
    let skills = (0..CLASSES).filter_map(|class| {
        let row: Vec<u8> = SKILLS
            .iter()
            .map(|row| row.id)
            .filter(|id| id % CLASSES == class && !SET_APART.contains(id))
            .collect();
        row.get((turn * 3 + usize::from(slot) + scene.name.len()) % row.len().max(1))
            .copied()
    });
    Some(Judgement {
        slot,
        mind: AiMind {
            tactic: turn.to_le_bytes()[0] % 4,
        },
        skills: skills.collect(),
    })
}
