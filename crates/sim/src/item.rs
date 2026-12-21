use crate::error::SimError;
use crate::prng::BattlePrng;
use crate::rules::{BattleRules, ItemFormula, ItemProfile};
use crate::state::{BattleState, StatusFlags};
use crate::status::apply_status_cure;
use crate::transaction::commit_on_success;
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
    let profile = rules.item_profile(item_id)?;
    commit_on_success(state, events, |next, recorded| {
        let outcome = apply_item_formula(next, target, profile)?;
        recorded.push(BattleEvent {
            actor,
            target,
            tokugi_id: item_id,
            outcome,
            target_hp_after: next.slot(target)?.hp,
        })
    })
}

fn apply_item_formula(
    state: &mut BattleState,
    target: u8,
    profile: ItemProfile,
) -> Result<ActionOutcome, SimError> {
    let synced = state.mode.uses_synced_prng();
    let amount = eval_item_heal(
        profile.min_effect,
        profile.max_effect,
        &mut state.prng,
        synced,
    );
    let unit = state.slot_mut(target)?;
    let cured = match profile.formula {
        ItemFormula::RestoreHp => {
            let before = unit.hp;
            unit.hp = unit.hp.saturating_add(amount).min(unit.max_hp);
            return Ok(ActionOutcome::Healed {
                amount: unit.hp.saturating_sub(before),
            });
        }
        ItemFormula::RestoreMp => {
            let before = unit.mp;
            unit.mp = unit.mp.saturating_add(amount).min(unit.max_mp);
            return Ok(ActionOutcome::Healed {
                amount: unit.mp.saturating_sub(before),
            });
        }
        ItemFormula::CurePoison => StatusFlags::POISON | StatusFlags::ENVENOM,
        ItemFormula::CureAilments => {
            StatusFlags::PARALYSIS | StatusFlags::SLEEP | StatusFlags::CONFUSION
        }
    };
    apply_status_cure(unit, cured);
    if unit.is_alive() {
        unit.hp = unit.hp.saturating_add(amount).min(unit.max_hp);
    }
    Ok(ActionOutcome::CuredStatus)
}
