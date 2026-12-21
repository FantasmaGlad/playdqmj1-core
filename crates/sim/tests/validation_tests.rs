mod fixture;

use fixture::{Tables, unit};
use playdqmj1_sim::{
    ActionKind, BattleMode, BattlePrng, BattleRules, BattleState, EventBuffer, MAX_SLOTS,
    PrngState, SimError, SlotAction, StatusFlags, resolve_action, resolve_ordered_turn,
    validate_action,
};

const RANDOM_CASES: usize = 20_000;

struct Sampler(PrngState);

impl Sampler {
    fn below(&mut self, bound: u32) -> u32 {
        (self.0.next_u32() >> 8) % bound
    }

    fn byte(&mut self, bound: u8) -> u8 {
        u8::try_from(self.below(u32::from(bound))).unwrap_or(0)
    }

    fn half(&mut self, bound: u16) -> u16 {
        u16::try_from(self.below(u32::from(bound))).unwrap_or(0)
    }

    fn state(&mut self) -> BattleState {
        let modes = [BattleMode::Solo, BattleMode::Arena, BattleMode::WifiSynced];
        let mut state = BattleState {
            mode: modes[usize::from(self.byte(3))],
            enemy_side_bit: 4,
            prng: BattlePrng::new(
                PrngState::new(self.0.next_u32(), self.0.next_u32()),
                PrngState::new(self.0.next_u32(), self.0.next_u32()),
            ),
            ..BattleState::default()
        };
        for (idx, slot) in state.combatants.iter_mut().enumerate() {
            if self.byte(8) == 0 {
                continue;
            }
            let hp = 1 + self.half(60);
            *slot = unit(u8::from(idx >= 4), hp, 80, 20, 1 + self.half(200));
            slot.hp = self.half(hp + 1);
            slot.mp = self.half(4);
            if self.byte(3) == 0 {
                slot.status = StatusFlags::new(self.half(0x80));
                slot.status_turns = [self.byte(4), self.byte(4), self.byte(4), self.byte(2)];
            }
        }
        state
    }

    fn action(&mut self, actor: u8) -> SlotAction {
        let kinds = [
            ActionKind::Attack,
            ActionKind::Defend,
            ActionKind::PsycheUp,
            ActionKind::Skill(1),
            ActionKind::Skill(2),
            ActionKind::Skill(39),
            ActionKind::Skill(41),
            ActionKind::Item(0),
            ActionKind::Item(1),
            ActionKind::Item(2),
            ActionKind::Item(3),
            ActionKind::Item(200),
        ];
        let kind = kinds[usize::from(self.byte(12))];
        SlotAction {
            actor,
            target: self.byte(9),
            kind,
            critical: self.byte(2) == 1,
        }
    }

    fn valid_plan(&mut self, state: &BattleState, rules: &BattleRules<'_>) -> Vec<SlotAction> {
        let mut plan = Vec::new();
        for actor in 0..8 {
            let action = self.action(actor);
            if validate_action(state, &action, rules).is_ok() {
                plan.insert(usize::from(self.byte(8)).min(plan.len()), action);
            }
        }
        plan
    }
}

fn order(actor: u8, target: u8, kind: ActionKind) -> SlotAction {
    SlotAction {
        actor,
        target,
        kind,
        critical: false,
    }
}

#[test]
fn reports_each_reason_an_action_cannot_be_ordered() -> Result<(), String> {
    let tables = Tables::synthetic();
    let rules = tables.rules()?;
    let mut state = BattleState::default();
    state.combatants[0] = unit(0, 50, 30, 10, 30);
    state.combatants[0].mp = 1;
    state.combatants[4] = unit(1, 50, 30, 10, 30);

    let check = |action: SlotAction| validate_action(&state, &action, &rules);
    assert_eq!(check(order(0, 4, ActionKind::Attack)), Ok(()));
    assert_eq!(check(order(0, 0, ActionKind::Item(2))), Ok(()));
    assert_eq!(
        check(order(8, 4, ActionKind::Attack)),
        Err(SimError::InvalidSlot { slot: 8 })
    );
    assert_eq!(
        check(order(1, 4, ActionKind::Attack)),
        Err(SimError::InactiveSlot { slot: 1 })
    );
    assert_eq!(
        check(order(0, 5, ActionKind::Attack)),
        Err(SimError::InactiveSlot { slot: 5 })
    );
    assert_eq!(
        check(order(0, 4, ActionKind::Skill(1))),
        Err(SimError::InsufficientMp {
            slot: 0,
            required: 2,
            available: 1,
        })
    );
    assert_eq!(
        check(order(4, 0, ActionKind::Skill(2))),
        Err(SimError::UnsupportedFormula {
            tokugi_id: 2,
            formula: 99,
        })
    );
    assert_eq!(
        check(order(0, 0, ActionKind::Item(3))),
        Err(SimError::UnsupportedItem {
            item_id: 3,
            formula: 0,
        })
    );
    assert_eq!(
        check(order(0, 0, ActionKind::Item(16))),
        Err(SimError::InvalidItem { item_id: 16 })
    );
    Ok(())
}

#[test]
fn rejects_oversized_and_duplicate_turn_plans() -> Result<(), String> {
    let tables = Tables::synthetic();
    let rules = tables.rules()?;
    let mut state = BattleState::default();
    state.combatants[0] = unit(0, 50, 30, 10, 30);
    state.combatants[4] = unit(1, 50, 30, 10, 30);
    let mut events = EventBuffer::new();

    let oversized = [order(0, 4, ActionKind::Attack); MAX_SLOTS + 1];
    assert_eq!(
        resolve_ordered_turn(&mut state, &oversized, &rules, &mut events),
        Err(SimError::TooManyActions {
            count: MAX_SLOTS + 1,
            max: MAX_SLOTS,
        })
    );
    let repeated = [
        order(4, 0, ActionKind::Attack),
        order(0, 4, ActionKind::Attack),
        order(4, 4, ActionKind::Defend),
    ];
    assert_eq!(
        resolve_ordered_turn(&mut state, &repeated, &rules, &mut events),
        Err(SimError::DuplicateActor { slot: 4 })
    );
    Ok(())
}

#[test]
fn an_item_formula_cannot_be_cast_as_a_skill() -> Result<(), String> {
    let tables = Tables::synthetic();
    let rules = tables.rules()?;
    let mut state = BattleState::default();
    state.combatants[0] = unit(0, 50, 30, 10, 30);
    for id in [191, 200] {
        let action = order(0, 0, ActionKind::Skill(id));
        let refused = Err(SimError::UnsupportedFormula {
            tokugi_id: id,
            formula: id,
        });
        assert!(!rules.supports_action(action.kind));
        assert_eq!(validate_action(&state, &action, &rules), refused);
        assert_eq!(
            resolve_action(&mut state, action, &rules, &mut EventBuffer::new()),
            refused
        );
    }
    Ok(())
}

#[test]
fn supports_action_follows_the_loaded_catalogs() -> Result<(), String> {
    let tables = Tables::synthetic();
    let rules = tables.rules()?;
    for kind in [
        ActionKind::Attack,
        ActionKind::Defend,
        ActionKind::PsycheUp,
        ActionKind::Skill(1),
        ActionKind::Item(0),
    ] {
        assert!(rules.supports_action(kind), "{kind:?}");
    }
    for kind in [
        ActionKind::Skill(2),
        ActionKind::Item(3),
        ActionKind::Item(16),
    ] {
        assert!(!rules.supports_action(kind), "{kind:?}");
    }
    Ok(())
}

#[test]
fn validation_and_resolution_agree_for_living_actors() -> Result<(), String> {
    let tables = Tables::synthetic();
    let rules = tables.rules()?;
    let mut sampler = Sampler(PrngState::new(3, 0x0BAD_CAFE));
    let mut refused = 0usize;
    for _ in 0..RANDOM_CASES {
        let mut state = sampler.state();
        let actor = sampler.byte(9);
        let action = sampler.action(actor);
        if state.slot(actor).is_ok_and(|unit| !unit.is_alive()) {
            continue;
        }
        let verdict = validate_action(&state, &action, &rules);
        let resolved = resolve_action(&mut state, action, &rules, &mut EventBuffer::new());
        assert_eq!(verdict, resolved, "{action:?}");
        refused += usize::from(verdict.is_err());
    }
    assert!(refused > RANDOM_CASES / 10);
    Ok(())
}

#[test]
fn a_turn_of_validated_actions_always_resolves() -> Result<(), String> {
    let tables = Tables::synthetic();
    let rules = tables.rules()?;
    let mut sampler = Sampler(PrngState::new(5, 0x5EED_1234));
    let mut full_turns = 0usize;
    for _ in 0..RANDOM_CASES {
        let mut state = sampler.state();
        let plan = sampler.valid_plan(&state, &rules);
        let resolved = resolve_ordered_turn(&mut state, &plan, &rules, &mut EventBuffer::new());
        assert!(resolved.is_ok(), "{resolved:?} for {plan:?}");
        full_turns += usize::from(plan.len() >= MAX_SLOTS / 2);
    }
    assert!(full_turns > RANDOM_CASES / 10);
    Ok(())
}
