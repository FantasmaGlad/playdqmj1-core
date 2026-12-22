use playdqmj1_formats::tables::ai::AiTables;
use playdqmj1_sim::{AiMind, AiScore, BattleState, FighterSpec, SimError, score_skill};

use crate::fixture::tables::Tables;
use crate::fixture::{Fault, Scene, fighter};

const DEFAULT_CLASS: usize = 0;
pub const WATCHED_CLASS: usize = 1;
pub const WATCHED_SKILL: u8 = 1;

pub struct Script {
    pub action: [u8; 256],
    correct: [u8; 2_048],
    pub intel: [u8; 2_560],
    pattern: [u8; 480],
}

impl Script {
    pub fn new(rules: &[(u16, i16, i16)]) -> Self {
        let mut script = Self {
            action: [0; 256],
            correct: [0; 2_048],
            intel: [1; 2_560],
            pattern: [0xFF; 480],
        };
        script.action[usize::from(WATCHED_SKILL)] = WATCHED_CLASS.to_le_bytes()[0];
        for (record, rule) in script.pattern[240..]
            .as_chunks_mut::<6>()
            .0
            .iter_mut()
            .zip(rules)
        {
            record[..2].copy_from_slice(&rule.0.to_le_bytes());
            record[2..4].copy_from_slice(&rule.1.to_le_bytes());
            record[4..].copy_from_slice(&rule.2.to_le_bytes());
        }
        assert_eq!(script.action[0], DEFAULT_CLASS.to_le_bytes()[0]);
        script
    }

    pub fn correct(mut self, skill_id: u8, tactic: u8, value: i16) -> Self {
        let offset = (usize::from(skill_id) * 4 + usize::from(tactic)) * 2;
        self.correct[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
        self
    }

    pub fn tables(&self) -> Result<AiTables<'_>, Fault> {
        Ok(AiTables::parse(
            &self.action,
            &self.correct,
            &self.intel,
            &self.pattern,
            &[0; 1_280],
            &[0; 768],
            &[0; 32],
        )?)
    }
}

pub fn duel() -> Scene {
    let wary = FighterSpec {
        wisdom: 300,
        ..fighter(&[1, 32, 61, 66])
    };
    Scene::new("minds", (11, 0x3C3C_3C3C), [vec![wary; 2], vec![wary]])
}

pub fn score(
    state: &mut BattleState,
    script: &Script,
    mind: AiMind,
) -> Result<Result<AiScore, SimError>, Fault> {
    let tables = Tables::synthetic();
    let rules = tables.rules()?;
    Ok(score_skill(
        state,
        0,
        mind,
        WATCHED_SKILL,
        &script.tables()?,
        &rules,
    ))
}

pub const fn rated(score: Option<i16>, missing_conditions: u16) -> AiScore {
    AiScore {
        score,
        missing_conditions,
    }
}
