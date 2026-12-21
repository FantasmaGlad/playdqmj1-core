#![no_std]

pub mod ai;
pub mod damage;
pub mod error;
pub mod events;
pub mod initiative;
pub mod item;
pub mod prng;
pub mod rules;
pub mod scout;
pub mod state;
pub mod status;
pub mod teams;
mod transaction;
pub mod turn;
pub mod validate;

pub use ai::{
    AiCandidate, AiScore, AiSelection, MAX_AI_CANDIDATES, score_ai_candidate, select_ai_action,
};
pub use damage::ResistanceOutcome;
pub use error::SimError;
pub use initiative::{InitiativeEntry, compute_initiative_score, sort_turn_order};
pub use item::{eval_item_heal, resolve_battle_item};
pub use prng::{AnsiLcg, BattlePrng, PrngState};
pub use rules::{BattleRules, FormulaKind, ItemFormula, ItemProfile, TokugiProfile};
pub use scout::{
    SCOUT_MAX_BP, ScoutResult, apply_scout_curve, eval_scout_contribution_bp,
    resolve_scout_attempt, roll_scout_success,
};
pub use state::{
    BattleMode, BattleState, Combatant, CombatantFlags, MAX_SLOTS, RESISTANCE_COUNT, StatKind,
    StatStages, StatusFlags,
};
pub use status::{
    PreActionGate, apply_stat_stage_delta, apply_status, apply_status_cure,
    check_pre_action_status, poison_tick_damage, roll_critical_ready, roll_evasion,
};
pub use teams::{BattleWinner, SIDE_SLOTS};
pub use turn::{
    ActionKind, ActionOutcome, BattleEvent, EventBuffer, MAX_TURN_EVENTS, SlotAction, TurnSummary,
    end_turn, resolve_action, resolve_ordered_turn, tick_end_of_turn,
};
pub use validate::validate_action;
