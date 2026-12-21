mod fixture;

use fixture::{Tables, unit};
use playdqmj1_formats::tables::ai::{AI_SCORE_VETO, AiTables};
use playdqmj1_sim::{AiCandidate, AiScore, BattleState, score_ai_candidate, select_ai_action};

const UNKNOWN_CONDITION: u16 = 14;
const GATED_CONDITION: u16 = 15;

fn pattern(rules: &[(u16, i16, i16)]) -> [u8; 240] {
    let mut raw = [0xFFu8; 240];
    for (record, (condition, if_true, if_false)) in raw.as_chunks_mut::<6>().0.iter_mut().zip(rules)
    {
        record[0..2].copy_from_slice(&condition.to_le_bytes());
        record[2..4].copy_from_slice(&if_true.to_le_bytes());
        record[4..6].copy_from_slice(&if_false.to_le_bytes());
    }
    raw
}

#[test]
fn unknown_conditions_are_counted_and_do_not_score() -> Result<(), String> {
    let tables = Tables::synthetic();
    let rules = tables.rules()?;
    let mut intel = [1u8; 2_560];
    let gate = usize::from(GATED_CONDITION) * 5;
    intel[gate..gate + 5].fill(0);
    let pattern = pattern(&[
        (13, 40, 0),
        (UNKNOWN_CONDITION, 1, AI_SCORE_VETO),
        (GATED_CONDITION, 2, 3),
        (511, 4, 5),
    ]);
    let ai = AiTables::parse(
        &[0u8; 256],
        &[0u8; 2_048],
        &intel,
        &pattern,
        &[0u8; 1_280],
        &[0u8; 768],
        &[0u8; 32],
    )
    .map_err(|e| format!("{e}"))?;

    let mut state = BattleState::default();
    state.combatants[0] = unit(0, 60, 20, 10, 15);
    state.combatants[4] = unit(1, 60, 20, 10, 15);
    assert_eq!(
        score_ai_candidate(&ai, &rules, &state, 0, 4, 0),
        AiScore {
            score: 40,
            unknown_conditions: 2,
        }
    );

    let attack = AiCandidate {
        tokugi_id: 0,
        target: 4,
        score: 0,
    };
    let mut candidates = [attack; 3];
    let mut prng = state.prng;
    let selection = select_ai_action(&ai, &rules, &state, 0, &mut candidates, &mut prng);
    assert_eq!(selection.action.map(|c| c.score), Some(40));
    assert_eq!(selection.unknown_conditions, 6);
    Ok(())
}
