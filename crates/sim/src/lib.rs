#![no_std]

pub mod damage;
pub mod error;
pub mod prng;
pub mod rules;
pub mod state;
pub mod turn;

pub use damage::{DamageEval, ResistanceOutcome};
pub use error::SimError;
pub use prng::{AnsiLcg, BattlePrng, PrngState};
pub use rules::{BattleRules, FormulaKind, TokugiProfile};
pub use state::{BattleMode, BattleState, Combatant, CombatantFlags, MAX_SLOTS, RESISTANCE_COUNT};
pub use turn::{
    ActionKind, ActionOutcome, BattleEvent, EventBuffer, MAX_TURN_EVENTS, SlotAction, TurnSummary,
    end_turn, resolve_action, resolve_turn,
};
