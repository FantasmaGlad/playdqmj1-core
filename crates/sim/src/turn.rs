use crate::ai::TurnMinds;
use crate::effects::Effect;
use crate::engine::{Engine, Step};
use crate::error::SimError;
use crate::events::ActionKind;
use crate::fighter::Marks;
use crate::initiative::{Entry, Lineup, item_score};
use crate::report::{BattleLog, BattleOrder, LogEvent};
use crate::rules::{BattleRules, SKILL_ATTACK};
use crate::skill::Scope;
use crate::state::{BattleState, MAX_SLOTS, item_slot, side_of};
use crate::validate::validate_plan;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TurnSummary {
    pub turn: u16,
    pub digest: u64,
    pub draws: u32,
}

type Plan = [Option<BattleOrder>; MAX_SLOTS];

pub fn resolve_turn(
    state: &mut BattleState,
    orders: &[BattleOrder],
    rules: &BattleRules<'_>,
    log: &mut BattleLog,
) -> Result<TurnSummary, SimError> {
    resolve(state, orders, None, rules, log)
}

pub fn resolve_turn_with_minds(
    state: &mut BattleState,
    orders: &[BattleOrder],
    minds: &TurnMinds<'_>,
    rules: &BattleRules<'_>,
    log: &mut BattleLog,
) -> Result<TurnSummary, SimError> {
    resolve(state, orders, Some(minds), rules, log)
}

fn resolve(
    state: &mut BattleState,
    orders: &[BattleOrder],
    minds: Option<&TurnMinds<'_>>,
    rules: &BattleRules<'_>,
    log: &mut BattleLog,
) -> Result<TurnSummary, SimError> {
    log.clear();
    let decided = minds.map_or([None; MAX_SLOTS], |minds| minds.minds);
    validate_plan(state, orders, rules, &decided)?;
    let mut next = *state;
    let mut engine = Engine::new(&mut next, rules, log);
    engine.minds = minds;
    if let Err(error) = engine.run_turn(orders) {
        log.clear();
        return Err(error);
    }
    let (turn, before) = (state.turn, state.generator().counter);
    *state = next;
    Ok(TurnSummary {
        turn,
        digest: state.state_digest(),
        draws: state.generator().counter.wrapping_sub(before),
    })
}

impl Engine<'_, '_> {
    fn run_turn(&mut self, orders: &[BattleOrder]) -> Step {
        let mut plan: Plan = [None; MAX_SLOTS];
        for order in orders {
            plan[usize::from(order.actor)] = Some(*order);
        }
        for fighter in &mut self.state.fighters {
            fighter.marks.clear(Marks::TURN_DONE);
        }
        self.aim_plan(&mut plan)?;
        let lineup = self.line_up(&plan)?;
        self.play(&plan, &lineup)?;
        if !self.is_over() {
            self.end_round()?;
        }
        for (slot, fighter) in self.state.fighters.iter_mut().enumerate() {
            if plan[slot].is_some() {
                fighter.last_skill = Some(self.chosen[slot]);
            }
        }
        let turn = self.state.turn;
        self.state.turn = turn.wrapping_add(1);
        self.log.push(LogEvent::TurnEnded { turn })?;
        if let Some(winner) = self.state.winner() {
            self.log.push(LogEvent::BattleEnded { winner })?;
        }
        Ok(())
    }

    fn aim_plan(&mut self, plan: &mut Plan) -> Step {
        for slot in (0u8..).take(MAX_SLOTS) {
            let own = self.plan_for(slot)?;
            let decided = own.is_some();
            let entry = &mut plan[usize::from(slot)];
            *entry = own.or(*entry);
            let Some(order) = entry.as_mut() else {
                continue;
            };
            if let ActionKind::Item(item_id) = order.kind {
                if self.rules.item(item_id)?.scope != Scope::Single {
                    let side = self.standing_members(side_of(order.target));
                    order.target = side.iter().next().unwrap_or(order.target);
                }
                self.chosen[usize::from(order.actor)] = item_id;
                continue;
            }
            let released = self.released_skill(slot);
            let skill_id = released.or(order.kind.skill_id()).unwrap_or(SKILL_ATTACK);
            self.chosen[usize::from(slot)] = skill_id;
            let skill = self.skill_of(slot, skill_id)?;
            if released.is_some() {
                self.release(slot);
            }
            if decided && released.is_none() {
                continue;
            }
            if skill.swings_weapon() && skill.spread {
                let foes = self.standing_members(1 - side_of(slot));
                order.target = foes.iter().next().unwrap_or(order.target);
            } else if released.is_some() || skill.spread {
                order.target = self.pick_target(slot, &skill)?;
            }
        }
        Ok(())
    }

    pub fn release(&mut self, slot: u8) {
        let effects = &mut self.fighter_mut(slot).effects;
        for effect in [Effect::PreparedRevival, Effect::PreparedHealing] {
            if effects.has(effect) {
                effects.set(effect, effects.level(effect), 0);
                break;
            }
        }
    }

    fn line_up(&mut self, plan: &Plan) -> Result<Lineup, SimError> {
        let mut lineup = Lineup::default();
        for side in [0, 1] {
            for slot in self.side_members(side).iter() {
                if plan[usize::from(slot)].is_some() {
                    let score = self.initiative_score(slot, self.chosen[usize::from(slot)])?;
                    lineup.push(slot, score);
                }
            }
        }
        for side in [0u8, 1] {
            let slot = item_slot(side);
            if plan[usize::from(slot)].is_some() {
                lineup.push(slot, item_score(usize::from(side)));
            }
        }
        self.sort_lineup(&mut lineup);
        Ok(lineup)
    }

    fn play(&mut self, plan: &Plan, lineup: &Lineup) -> Step {
        let entries = lineup.as_slice();
        let mut earlier = [0u8; MAX_SLOTS];
        for (index, &Entry { slot, .. }) in entries.iter().enumerate() {
            earlier[index] = slot;
            let Some(order) = plan[usize::from(slot)] else {
                continue;
            };
            if let ActionKind::Item(item_id) = order.kind {
                let item = self.rules.item(item_id)?;
                self.use_item(slot, order.target, item)?;
            } else {
                self.act(slot, order.target, &earlier[..index])?;
            }
            if self.is_over() {
                break;
            }
        }
        Ok(())
    }
}
