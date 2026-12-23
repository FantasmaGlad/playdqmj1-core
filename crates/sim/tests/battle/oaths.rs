use playdqmj1_sim::{
    AiMind, BattleLog, FighterSpec, LogEvent, SimError, Traits, TurnMinds, resolve_turn_with_minds,
};

use crate::fixture::tables::Tables;
use crate::fixture::{Fault, Scene, attack, cast, fighter};

const OATH: usize = 182;
const RELEASED: usize = 244;
const RANDOM_ALLY: u8 = 10;
const FAVOURED: i16 = 20_000;

fn quick() -> FighterSpec {
    FighterSpec {
        agility: 900,
        ..fighter(&[])
    }
}

fn oath(seed: u32) -> Scene {
    let keeper = FighterSpec {
        wisdom: 200,
        max_hp: 900,
        ..fighter(&[182])
    };
    let victim = FighterSpec {
        max_hp: 1,
        ..fighter(&[])
    };
    let teams = [vec![keeper, victim, fighter(&[])], vec![quick()]];
    Scene::new("oath", (900 + seed, 0x3141_2718), teams)
        .think(0, 0)
        .turn(&[attack(4, 1)])
}

#[test]
fn a_released_revival_is_granted_before_its_bearer_aims_again() -> Result<(), Fault> {
    let mut tables = Tables::synthetic();
    tables.correct[OATH * 8..OATH * 8 + 2].copy_from_slice(&FAVOURED.to_le_bytes());
    tables.aims_by_wit[RELEASED * 5..RELEASED * 5 + 5].fill(RANDOM_ALLY);
    for (seed, revived) in [
        (2, true),
        (9, true),
        (32, true),
        (11, false),
        (14, false),
        (25, false),
        (36, false),
    ] {
        let scene = oath(seed);
        let mut state = scene.start()?;
        for orders in [&scene.turns[0][..], &[cast(2, 235, 2), cast(4, 235, 4)]] {
            scene.resolve(&mut state, orders, &tables, &mut BattleLog::new())?;
        }
        let view = state.foe_view(1).ok_or("missing fighter")?;
        assert_eq!(view.alive, revived, "{seed}");
    }
    Ok(())
}

#[test]
fn an_error_after_some_actions_leaves_the_state_and_an_empty_log() -> Result<(), Fault> {
    let keeper = FighterSpec {
        traits: Traits::from_bits(Traits::DOUBLE_ACTION).ok_or("trait")?,
        ..fighter(&[9, 182])
    };
    let scene = Scene::new(
        "broken_oath",
        (5, 0x5A5A_5A5A),
        [vec![keeper], vec![quick()]],
    )
    .turn(&[cast(0, 182, 0)]);
    let start = scene.play()?.state;
    let (known, mut tables) = (Tables::synthetic(), Tables::synthetic());
    let rules = known.rules()?;
    let mut minds = [None; 8];
    minds[0] = Some(AiMind::default());
    for (class, broken) in [(tables.action[9], false), (200, true)] {
        tables.action[9] = class;
        let thinkers = TurnMinds {
            tables: tables.minds()?,
            minds,
        };
        let (mut state, mut log) = (start, BattleLog::new());
        log.push(LogEvent::Left { target: 6 })?;
        let outcome =
            resolve_turn_with_minds(&mut state, &[attack(4, 0)], &thinkers, &rules, &mut log);
        let fault = SimError::MissingCatalog { name: "AiTables" };
        assert_eq!(outcome.err(), broken.then_some(fault));
        assert_eq!(state == start, broken);
        assert_eq!(log == BattleLog::new(), broken);
    }
    Ok(())
}
