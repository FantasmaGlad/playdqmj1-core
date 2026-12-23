use playdqmj1_core::formats::tables::ai::{
    AI_ACTION_LEN, AI_CORRECT_LEN, AI_INTEL_LEN, AI_PATTERN_BLOCK_BYTES, AI_TARGET_ALLY_LEN,
    AI_TARGET_ENEMY_LEN, AI_TARGET_ITEM_LEN, AiTables,
};
use playdqmj1_core::formats::tables::growth::DamageTable;
use playdqmj1_core::formats::tables::skill::TokugiTable;
use playdqmj1_core::proto::{SEED_LEN, seed_turn, turn_prng_words};
use playdqmj1_core::sim::{
    ActionKind, BattleLog, BattleMode, BattleOrder, BattlePrng, BattleRules, BattleState,
    FighterSpec, Inventory, LogEvent, PrngState, TeamSpec, resolve_turn,
};

const MATCH_ID: u64 = 0x1122_3344_5566_7788;
const SEED: [u8; SEED_LEN] = [0xA5; SEED_LEN];

#[test]
fn a_turn_is_seeded_played_and_reported_under_one_index() -> Result<(), Box<dyn std::error::Error>>
{
    let (damage, tokugi) = (vec![0; 256 * 8], vec![0; 256 * 40]);
    let mind = [0; AI_INTEL_LEN];
    let minds = AiTables::parse(
        &mind[..AI_ACTION_LEN],
        &mind[..AI_CORRECT_LEN],
        &mind,
        &mind[..AI_PATTERN_BLOCK_BYTES],
        &mind[..AI_TARGET_ALLY_LEN],
        &mind[..AI_TARGET_ENEMY_LEN],
        &mind[..AI_TARGET_ITEM_LEN],
    )?;
    let rules = BattleRules::new(
        DamageTable::parse(&damage)?,
        TokugiTable::parse(&tokugi)?,
        &minds,
    )?;
    let side = TeamSpec {
        fighters: &[FighterSpec::default()],
        items: Inventory::default(),
    };
    let solo = PrngState::new(3, 5);
    let prng = BattlePrng::new(solo, PrngState::default());
    let mut state = BattleState::start(BattleMode::WifiSynced, prng, [side; 2])?;
    let orders = [0, 4].map(|slot| BattleOrder {
        actor: slot,
        target: slot,
        kind: ActionKind::Defend,
    });
    for turn in 0..3 {
        assert_eq!(state.turn(), turn);
        seed_turn(&mut state, MATCH_ID, &SEED);
        let [counter, value] = turn_prng_words(MATCH_ID, &SEED, turn);
        let seeded = BattlePrng::new(solo, PrngState::new(counter, value));
        assert_eq!(*state.prng(), seeded);
        let mut log = BattleLog::new();
        let summary = resolve_turn(&mut state, &orders, &rules, &mut log)?;
        assert_eq!(summary.turn, turn);
        assert_eq!(log.as_slice().last(), Some(&LogEvent::TurnEnded { turn }));
    }
    Ok(())
}
