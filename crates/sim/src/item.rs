use crate::error::SimError;
use crate::prng::BattlePrng;
use crate::rules::BattleRules;
use crate::state::{BattleState, StatusFlags};
use crate::status::apply_status_cure;
use crate::turn::{ActionOutcome, BattleEvent, EventBuffer};

pub fn eval_item_heal(min_val: u8, max_val: u8, prng: &mut BattlePrng, synced: bool) -> u16 {
    let raw = prng.next_u32(synced);
    let lo = i32::from(min_val);
    let hi = i32::from(max_val);
    let span = hi - lo + 1;
    if span <= 0 {
        return u16::from(min_val);
    }
    let rem = raw % u32::try_from(span).unwrap_or(1);
    let total = lo + i32::try_from(rem).unwrap_or(0);
    u16::try_from(total).unwrap_or(0)
}

pub fn resolve_battle_item(
    state: &mut BattleState,
    actor: u8,
    target: u8,
    item_id: u8,
    rules: &BattleRules<'_>,
    events: &mut EventBuffer,
) -> Result<(), SimError> {
    let items = rules
        .items()
        .ok_or(SimError::MissingCatalog { name: "ItemTbl" })?;
    let damage_items = rules.damage_items().ok_or(SimError::MissingCatalog {
        name: "DamageItemTbl",
    })?;
    let idx = usize::from(item_id);
    let entry = items.get(idx).ok_or(SimError::InvalidItem { item_id })?;
    let formula = damage_items
        .formula_index(idx)
        .ok_or(SimError::InvalidItem { item_id })?;
    let synced = state.mode.uses_synced_prng();
    let outcome = apply_item_formula(
        state,
        target,
        formula,
        entry.min_effect(),
        entry.max_effect(),
        synced,
    )?;
    let hp_after = state.slot(target)?.hp;
    events.push(BattleEvent {
        actor,
        target,
        tokugi_id: item_id,
        outcome,
        target_hp_after: hp_after,
    })
}

fn apply_item_formula(
    state: &mut BattleState,
    target: u8,
    formula: u8,
    min_val: u8,
    max_val: u8,
    synced: bool,
) -> Result<ActionOutcome, SimError> {
    match formula {
        191..=196 => {
            let heal = eval_item_heal(min_val, max_val, &mut state.prng, synced);
            let unit = state.slot_mut(target)?;
            let before = unit.hp;
            unit.hp = unit.hp.saturating_add(heal).min(unit.max_hp);
            Ok(ActionOutcome::Healed {
                amount: unit.hp.saturating_sub(before),
            })
        }
        197..=200 => {
            let heal = eval_item_heal(min_val, max_val, &mut state.prng, synced);
            let unit = state.slot_mut(target)?;
            let mask = if formula == 197 {
                StatusFlags::POISON | StatusFlags::ENVENOM
            } else {
                StatusFlags::PARALYSIS | StatusFlags::SLEEP | StatusFlags::CONFUSION
            };
            let _ = apply_status_cure(unit, mask);
            if heal > 0 && unit.is_alive() {
                unit.hp = unit.hp.saturating_add(heal).min(unit.max_hp);
            }
            Ok(ActionOutcome::CuredStatus)
        }
        39 | 201..=205 => {
            let restore = eval_item_heal(min_val, max_val, &mut state.prng, synced);
            let unit = state.slot_mut(target)?;
            let before = unit.mp;
            unit.mp = unit.mp.saturating_add(restore).min(unit.max_mp);
            Ok(ActionOutcome::Healed {
                amount: unit.mp.saturating_sub(before),
            })
        }
        other => Err(SimError::UnsupportedFormula {
            tokugi_id: 0,
            formula: other,
        }),
    }
}
