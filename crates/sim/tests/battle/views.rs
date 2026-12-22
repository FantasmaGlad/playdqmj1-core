use playdqmj1_sim::{
    ActiveEffect, BattleState, FighterSpec, FoeView, MonsterView, Stage, StatKind,
};

use crate::fixture::{Fault, Scene, cast, fighter};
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

#[test]
fn a_memorized_skill_is_shown_to_its_owner_and_can_be_ordered() -> Result<(), Fault> {
    let pupil = FighterSpec {
        agility: 900,
        ..fighter(&[197])
    };
    let scene = Scene::new(
        "lesson",
        (80, 0x1C1C_1C1C),
        [vec![fighter(&[9])], vec![pupil]],
    )
    .turn(&[cast(4, 197, 4), cast(0, 9, 4)])
    .turn(&[cast(4, 9, 0)]);
    let learned = |count| -> Result<Option<u8>, Fault> {
        let state = scene.up_to(count).play()?.state;
        let view = state.monster_view(4).ok_or("missing fighter")?;
        assert_eq!(view.learned_skill, state.learned_skill(4));
        Ok(view.learned_skill)
    };
    assert_eq!(
        [learned(0)?, learned(1)?, learned(2)?],
        [None, Some(9), Some(9)]
    );
    Ok(())
}
