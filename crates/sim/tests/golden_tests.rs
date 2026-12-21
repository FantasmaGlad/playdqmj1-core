mod fixture;

use fixture::{Tables, unit};
use playdqmj1_sim::ActionKind::{Attack, Defend, Item, PsycheUp, Skill};
use playdqmj1_sim::ActionOutcome::{
    Absorbed, Bounced, CriticalDamage, CuredStatus, Evaded, Guarded, Healed, HitDamage, Immune,
    PoisonTick, SkippedDead, StatChanged, StatusBlocked, TensionUp,
};
use playdqmj1_sim::{
    ActionKind, ActionOutcome, BattleMode, BattlePrng, BattleState, BattleWinner, EventBuffer,
    PrngState, SimError, SlotAction, StatKind, StatusFlags, apply_status, resolve_ordered_turn,
};

type Order = (u8, u8, ActionKind);
type Event = (u8, u8, u8, ActionOutcome, u16);

struct Turn {
    plan: &'static [Order],
    digest: u64,
    events: &'static [Event],
}

const OPENING_DIGEST: u64 = 0x315D_7638_9367_737D;
const TURNS: [Turn; 6] = [
    Turn {
        plan: &[
            (0, 4, Skill(1)),
            (1, 1, PsycheUp),
            (2, 5, Attack),
            (4, 0, Attack),
            (5, 5, Defend),
            (6, 1, Skill(1)),
        ],
        digest: 0xC566_6314_DB31_FD82,
        events: &[
            (5, 5, 218, StatusBlocked, 130),
            (6, 1, 1, Absorbed { amount: 26 }, 120),
            (2, 5, 0, HitDamage { amount: 23 }, 107),
            (0, 4, 1, HitDamage { amount: 54 }, 56),
            (4, 0, 0, CriticalDamage { amount: 61 }, 29),
            (1, 1, 220, TensionUp { stage: 1 }, 120),
            (2, 2, 0, PoisonTick { amount: 5 }, 75),
        ],
    },
    Turn {
        plan: &[
            (0, 5, Skill(1)),
            (1, 5, Attack),
            (2, 2, Item(1)),
            (4, 1, Attack),
            (5, 5, Skill(41)),
            (6, 2, Skill(1)),
        ],
        digest: 0xCDFE_F4C7_DCF8_6310,
        events: &[
            (2, 2, 1, CuredStatus, 80),
            (6, 2, 1, Bounced { amount: 24 }, 80),
            (0, 5, 1, Immune, 107),
            (4, 1, 0, HitDamage { amount: 22 }, 98),
            (1, 5, 0, HitDamage { amount: 59 }, 48),
            (5, 5, 41, StatusBlocked, 48),
        ],
    },
    Turn {
        plan: &[
            (0, 6, Skill(1)),
            (1, 4, Attack),
            (2, 0, Item(0)),
            (4, 2, Attack),
            (5, 0, Attack),
            (6, 6, PsycheUp),
        ],
        digest: 0xB62E_BD81_CAED_AF9F,
        events: &[
            (2, 0, 0, Healed { amount: 37 }, 66),
            (6, 6, 220, TensionUp { stage: 1 }, 70),
            (0, 6, 1, HitDamage { amount: 52 }, 18),
            (4, 2, 0, HitDamage { amount: 24 }, 56),
            (1, 4, 0, HitDamage { amount: 39 }, 17),
            (5, 2, 0, HitDamage { amount: 34 }, 22),
        ],
    },
    Turn {
        plan: &[
            (0, 0, Item(2)),
            (1, 6, Attack),
            (2, 4, Attack),
            (4, 4, Defend),
            (5, 1, Attack),
            (6, 1, Attack),
        ],
        digest: 0x21D3_3E5D_A566_CE03,
        events: &[
            (4, 4, 218, Guarded, 17),
            (6, 1, 0, HitDamage { amount: 30 }, 68),
            (2, 4, 0, HitDamage { amount: 14 }, 3),
            (0, 0, 2, Healed { amount: 6 }, 66),
            (1, 6, 0, HitDamage { amount: 42 }, 0),
            (5, 4, 0, Evaded, 3),
        ],
    },
    Turn {
        plan: &[
            (0, 5, Skill(1)),
            (1, 1, Skill(41)),
            (2, 4, Attack),
            (5, 5, PsycheUp),
            (6, 0, Attack),
            (4, 0, Skill(1)),
        ],
        digest: 0x75E3_892C_52C7_0C58,
        events: &[
            (2, 4, 0, HitDamage { amount: 26 }, 0),
            (6, 0, 0, SkippedDead, 66),
            (4, 0, 1, SkippedDead, 66),
            (0, 5, 1, Immune, 48),
            (5, 5, 220, TensionUp { stage: 1 }, 48),
            (
                1,
                1,
                41,
                StatChanged {
                    stat: StatKind::Attack,
                    stage: 2,
                },
                68,
            ),
        ],
    },
    Turn {
        plan: &[
            (6, 1, Attack),
            (5, 1, Attack),
            (4, 1, Attack),
            (2, 5, Attack),
            (1, 5, Attack),
            (0, 5, Skill(1)),
        ],
        digest: 0xBD4D_6C17_61B6_E2FE,
        events: &[
            (2, 5, 0, HitDamage { amount: 27 }, 21),
            (6, 1, 0, SkippedDead, 68),
            (0, 5, 1, Immune, 21),
            (4, 1, 0, SkippedDead, 68),
            (1, 5, 0, HitDamage { amount: 54 }, 0),
            (5, 1, 0, SkippedDead, 68),
        ],
    },
];

fn opening_state() -> Result<BattleState, SimError> {
    let mut first = [
        unit(0, 90, 40, 24, 60),
        unit(0, 120, 90, 30, 25),
        unit(0, 80, 70, 20, 90),
    ];
    let mut second = [
        unit(1, 110, 60, 28, 55),
        unit(1, 130, 80, 40, 20),
        unit(1, 70, 50, 16, 95),
    ];
    first[0].wisdom = 260;
    first[1].resistances[1] = 7;
    first[2].resistances[1] = 6;
    apply_status(&mut first[2], StatusFlags::POISON, 1);
    second[0].evasion_tier = 2;
    second[2].evasion_tier = 2;
    second[1].resistances[1] = 5;
    second[2].wisdom = 120;
    second[2].crit_denom = 21;
    apply_status(&mut second[0], StatusFlags::SLEEP, 2);
    apply_status(&mut second[1], StatusFlags::PARALYSIS, 3);
    apply_status(&mut second[1], StatusFlags::CONFUSION, 1);
    apply_status(&mut second[2], StatusFlags::DAZZLE, 1);
    let prng = BattlePrng::new(PrngState::new(1, 2), PrngState::new(17, 0x0D15_EA5E));
    BattleState::from_teams(BattleMode::WifiSynced, prng, [&first, &second])
}

#[test]
fn a_fixed_battle_keeps_its_events_and_digests() -> Result<(), String> {
    let tables = Tables::synthetic();
    let rules = tables.rules()?;
    let mut state = opening_state().map_err(|e| format!("{e}"))?;
    let mut events = EventBuffer::new();
    assert_eq!(state.state_digest(), OPENING_DIGEST);
    for (index, turn) in TURNS.iter().enumerate() {
        assert_eq!(state.winner(), None);
        let actions: Vec<SlotAction> = turn
            .plan
            .iter()
            .map(|&(actor, target, kind)| SlotAction {
                actor,
                target,
                kind,
                critical: false,
            })
            .collect();
        let summary = resolve_ordered_turn(&mut state, &actions, &rules, &mut events)
            .map_err(|e| format!("{e}"))?;
        let recorded: Vec<Event> = events
            .as_slice()
            .iter()
            .map(|e| (e.actor, e.target, e.tokugi_id, e.outcome, e.target_hp_after))
            .collect();
        assert_eq!(recorded, turn.events, "turn {index}");
        assert_eq!(summary.post_digest, turn.digest, "turn {index}");
        assert_eq!(state.state_digest(), turn.digest, "turn {index}");
    }
    assert_eq!(state.winner(), Some(BattleWinner::Side(0)));
    Ok(())
}
