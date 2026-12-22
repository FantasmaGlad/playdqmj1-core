use playdqmj1_sim::{ActiveEffect, BattleState, FoeView, MonsterView, Stage, StatKind};

use crate::fixture::Fault;
use crate::scenes;

fn views(state: &BattleState) -> Vec<(MonsterView, FoeView)> {
    (0..8)
        .filter_map(|slot| state.monster_view(slot).zip(state.foe_view(slot)))
        .collect()
}

#[test]
fn a_public_view_shows_conditions_without_their_counters() -> Result<(), Fault> {
    let mut hidden = 0;
    for scene in scenes::all() {
        for count in 1..=scene.turns.len() {
            for (own, foe) in views(&scene.up_to(count).play()?.state) {
                let counted: Vec<ActiveEffect> = own.effects.iter().collect();
                let silent = counted
                    .iter()
                    .map(|held| ActiveEffect { turns: 0, ..*held });
                assert!(foe.effects.iter().eq(silent), "{}", scene.name);
                hidden += counted.iter().filter(|held| held.turns != 0).count();
                for &stat in StatKind::ALL {
                    let stage = own.stages.get(stat);
                    let silent = Stage { turns: 0, ..stage };
                    assert_eq!(foe.stages.get(stat), silent, "{}", scene.name);
                    hidden += usize::from(stage.turns != 0);
                }
            }
        }
    }
    assert!(hidden > 100, "{hidden}");
    Ok(())
}
