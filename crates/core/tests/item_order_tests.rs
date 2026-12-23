use playdqmj1_core::formats::tables::ai::{
    AI_ACTION_LEN, AI_CORRECT_LEN, AI_INTEL_LEN, AI_PATTERN_BLOCK_BYTES, AI_TARGET_ALLY_LEN,
    AI_TARGET_ENEMY_LEN, AI_TARGET_ITEM_LEN, AiTables,
};
use playdqmj1_core::formats::tables::growth::{DamageItemTable, DamageTable};
use playdqmj1_core::formats::tables::item::ItemTable;
use playdqmj1_core::formats::tables::skill::TokugiTable;
use playdqmj1_core::proto::{
    Board, ClientMessage, DIGEST_KEY_LEN, DigestKey, Events, Incoming, MAX_CLIENT_FRAME,
    MAX_SERVER_FRAME, OrderList, ServerMessage, ShownEvent, SubmitOrders, TurnResolved,
    decode_client_frame, decode_server_frame, encode_client_frame, encode_server_frame,
    turn_digest,
};
use playdqmj1_core::sim::{
    ActionKind, BattleLog, BattleMode, BattleOrder, BattlePrng, BattleRules, BattleState,
    FighterSpec, Inventory, ItemStack, LogEvent, TeamSpec, item_slot, resolve_turn, validate_order,
    validate_orders,
};

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

const HERB: u8 = 1;
const HEALING_FORMULA: u8 = 192;

fn sent_orders(orders: &[BattleOrder]) -> TestResult<Vec<BattleOrder>> {
    let message = ClientMessage::SubmitOrders(SubmitOrders {
        match_id: 1,
        turn: 0,
        orders: OrderList::new(orders)?,
    });
    let mut frame = [0; MAX_CLIENT_FRAME];
    let len = encode_client_frame(&message, &mut frame)?;
    match decode_client_frame(&frame[..len])? {
        Incoming::Message(ClientMessage::SubmitOrders(submit)) => {
            Ok(submit.orders.as_slice().to_vec())
        }
        other => Err(format!("unexpected {other:?}").into()),
    }
}

fn sent_events(state: &BattleState, log: &BattleLog) -> TestResult<Vec<ShownEvent>> {
    let own = state.monster_view(4).ok_or("own view")?;
    let foe = state.foe_view(0).ok_or("foe view")?;
    let sides = [0, 1].map(|side| state.side_view(side).unwrap_or_default());
    let resolved = ServerMessage::TurnResolved(TurnResolved {
        match_id: 1,
        turn: 0,
        turn_digest: turn_digest(&DigestKey([0; DIGEST_KEY_LEN]), 1, 0, state.state_digest()),
        next_deadline_ms: None,
        board: Board::new(&[own], &[foe], sides)?,
        events: Events::new(log.as_slice(), 1)?,
    });
    let mut frame = vec![0; MAX_SERVER_FRAME];
    let len = encode_server_frame(&resolved, &mut frame)?;
    match decode_server_frame(&frame[..len])? {
        Incoming::Message(ServerMessage::TurnResolved(turn)) => Ok(turn.events.iter().collect()),
        other => Err(format!("unexpected {other:?}").into()),
    }
}

#[test]
fn an_item_order_and_its_event_cross_the_protocol() -> TestResult {
    let (damage, tokugi) = (vec![0; 256 * 8], vec![0; 256 * 40]);
    let mut damage_items = vec![0; 2 * 8];
    damage_items[8] = HEALING_FORMULA;
    let mut items = b"ITEM\x02\0\0\0".to_vec();
    items.extend([0; 2 * 92]);
    items[8 + 92 + 1] = 100;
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
    )?
    .with_items(
        DamageItemTable::parse(&damage_items)?,
        ItemTable::parse(&items)?,
    );
    let fighters = [FighterSpec::default()];
    let side = |stock: &[ItemStack]| -> TestResult<TeamSpec<'_>> {
        Ok(TeamSpec {
            fighters: &fighters,
            items: Inventory::new(stock)?,
        })
    };
    let herb = ItemStack {
        item_id: HERB,
        count: 1,
    };
    let teams = [side(&[])?, side(&[herb])?];
    let mut state = BattleState::start(BattleMode::WifiSynced, BattlePrng::default(), teams)?;
    let given = BattleOrder {
        actor: item_slot(1),
        target: 4,
        kind: ActionKind::Item(HERB),
    };
    validate_order(&state, &given, &rules)?;
    let defend = |slot| BattleOrder {
        actor: slot,
        target: slot,
        kind: ActionKind::Defend,
    };
    let mut orders = sent_orders(&[defend(4), given])?;
    validate_orders(&state, 1, &orders, &rules)?;
    orders.push(defend(0));
    let mut log = BattleLog::new();
    resolve_turn(&mut state, &orders, &rules, &mut log)?;
    let used = LogEvent::ItemUsed {
        actor: item_slot(1),
        item_id: HERB,
        consumed: true,
    };
    assert!(log.as_slice().contains(&used), "{:?}", log.as_slice());
    let told = log.as_slice().iter().copied().map(ShownEvent::Told);
    assert!(sent_events(&state, &log)?.into_iter().eq(told));
    Ok(())
}
