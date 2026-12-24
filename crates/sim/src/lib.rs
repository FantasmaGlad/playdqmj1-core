#![no_std]

mod action;
mod aftermath;
pub mod ai;
mod aim;
mod amount;
pub mod cast;
mod chance;
mod coded;
mod damage;
mod deed;
mod digest;
pub mod effects;
mod engine;
pub mod error;
mod estimate;
pub mod events;
mod family;
mod fighter;
mod gate;
mod gauge;
mod initiative;
pub mod prng;
mod reaction;
pub mod report;
pub mod roster;
pub mod rules;
pub mod scout;
mod screen;
mod skill;
pub mod spec;
pub mod state;
pub mod teams;
pub mod turn;
mod upkeep;
pub mod validate;
pub mod view;
mod vitality;

pub use ai::{
    AiChoice, AiMind, AiScore, FoeScript, SCRIPT_ACTIONS, SCRIPT_PATTERNS, TurnMinds, choose_skill,
    choose_target, score_skill, supports_ai_condition,
};
pub use effects::{
    ActiveEffect, EFFECT_COUNT, Effect, EffectSet, MAX_EFFECT_TURNS, STAGE_LIMIT, STAT_COUNT,
    Stage, StageSet,
};
pub use error::SimError;
pub use events::ActionKind;
pub use fighter::MAX_TENSION;
pub use prng::{AnsiLcg, BattlePrng, PrngState};
pub use report::{
    BattleLog, BattleOrder, ChangeSource, LogEvent, LossCause, LostCause, MAX_LOG_EVENTS,
    MissCause, Outline, Secret, SideEffect,
};
pub use roster::{
    FighterStats, MemberFault, MonsterOrigin, RosterError, RosterRules, RosterTables,
    SKILL_GROUP_COUNT, SkillGroup, TeamMember, TeamRefusal,
};
pub use rules::{BattleRules, RULES_VERSION};
pub use scout::{
    SCOUT_MAX_BP, ScoutOdds, ScoutResult, ScoutTarget, apply_scout_curve,
    eval_scout_contribution_bp, resolve_scout_attempt, roll_scout_success,
};
pub use spec::{
    FighterSpec, Inventory, ItemStack, MAX_ITEM_STACKS, MAX_KNOWN_SKILLS, SkillList, TeamSpec,
    Traits,
};
pub use state::{
    BattleMode, BattleState, MAX_SLOTS, MAX_TEAM_SIZE, RESISTANCE_COUNT, SIDE_SLOTS, StatKind,
    item_slot,
};
pub use teams::{BattleWinner, MAX_LEVEL, MAX_VITALITY};
pub use turn::{TurnSummary, resolve_turn, resolve_turn_with_minds};
pub use validate::{validate_order, validate_orders};
pub use view::{FoeView, MonsterView, SideView};
