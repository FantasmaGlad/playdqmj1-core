use playdqmj1_formats::tables::ai::AiTables;

use crate::ai::{AiMind, TurnMinds};
use crate::deed::Deed;
use crate::effects::Effect;
use crate::error::SimError;
use crate::family::Rule;
use crate::family::revival::Revival;
use crate::fighter::{Fighter, Marks, Standing};
use crate::report::{BattleLog, ChangeSource, LogEvent, LossCause, MissCause};
use crate::rules::{BattleRules, SKILL_ATTACK, SKILL_RELEASED_HEALING, SKILL_RELEASED_REVIVAL};
use crate::skill::{GROUP_WEAPONS, Scope, Skill};
use crate::state::{BattleState, MAX_SLOTS, MAX_TEAM_SIZE, StatKind, first_slot, side_of};

pub(crate) type Step = Result<(), SimError>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Slots {
    ids: [u8; MAX_SLOTS],
    len: usize,
}

impl Slots {
    pub fn one(slot: u8) -> Self {
        let mut slots = Self::default();
        slots.push(slot);
        slots
    }

    pub fn push(&mut self, slot: u8) {
        if let Some(entry) = self.ids.get_mut(self.len) {
            *entry = slot;
            self.len += 1;
        }
    }

    pub fn as_slice(&self) -> &[u8] {
        &self.ids[..self.len]
    }

    pub fn iter(self) -> impl Iterator<Item = u8> {
        self.ids.into_iter().take(self.len)
    }
}

pub(crate) struct Engine<'a, 'r> {
    pub state: &'a mut BattleState,
    pub rules: &'a BattleRules<'r>,
    pub log: &'a mut BattleLog,
    pub chosen: [u8; MAX_SLOTS],
    pub minds: Option<&'a TurnMinds<'a>>,
    pub acted_twice: [bool; MAX_SLOTS],
    pub doomed: [bool; MAX_SLOTS],
}

impl<'a, 'r> Engine<'a, 'r> {
    pub const fn new(
        state: &'a mut BattleState,
        rules: &'a BattleRules<'r>,
        log: &'a mut BattleLog,
    ) -> Self {
        Self {
            state,
            rules,
            log,
            chosen: [SKILL_ATTACK; MAX_SLOTS],
            minds: None,
            acted_twice: [false; MAX_SLOTS],
            doomed: [false; MAX_SLOTS],
        }
    }

    pub fn mind_of(&self, slot: u8) -> Option<(&'a AiTables<'a>, AiMind)> {
        let minds = self.minds?;
        let mind = minds.minds.get(usize::from(slot)).copied().flatten()?;
        Some((&minds.tables, mind))
    }

    pub const fn released_skill(&self, slot: u8) -> Option<u8> {
        if self.has(slot, Effect::PreparedRevival) {
            Some(SKILL_RELEASED_REVIVAL)
        } else if self.has(slot, Effect::PreparedHealing) {
            Some(SKILL_RELEASED_HEALING)
        } else {
            None
        }
    }
}

impl Engine<'_, '_> {
    pub fn draw(&mut self) -> u32 {
        let synced = self.state.mode.uses_synced_prng();
        self.state.prng.next_u32(synced)
    }

    pub fn roll(&mut self, sides: u32) -> u32 {
        self.draw().checked_rem(sides).unwrap_or(0)
    }

    pub fn roll_i32(&mut self, sides: i32) -> i32 {
        let sides = u32::try_from(sides).unwrap_or(0);
        i32::try_from(self.roll(sides)).unwrap_or(0)
    }

    pub const fn fighter(&self, slot: u8) -> &Fighter {
        &self.state.fighters[slot as usize % MAX_SLOTS]
    }

    pub const fn fighter_mut(&mut self, slot: u8) -> &mut Fighter {
        &mut self.state.fighters[slot as usize % MAX_SLOTS]
    }

    pub const fn is_up(&self, slot: u8) -> bool {
        self.fighter(slot).is_up()
    }

    pub const fn has(&self, slot: u8, effect: Effect) -> bool {
        self.fighter(slot).has(effect)
    }

    pub const fn marked(&self, slot: u8, mark: u8) -> bool {
        self.fighter(slot).marks.has(mark)
    }

    pub fn is_over(&self) -> bool {
        self.state.winner().is_some()
    }

    pub fn side_members(&self, side: usize) -> Slots {
        let mut slots = Slots::default();
        for slot in (first_slot(side)..).take(MAX_TEAM_SIZE) {
            if self.fighter(slot).standing != Standing::Absent {
                slots.push(slot);
            }
        }
        slots
    }

    pub fn standing_members(&self, side: usize) -> Slots {
        let mut slots = Slots::default();
        for slot in self.side_members(side).iter() {
            if self.is_up(slot) {
                slots.push(slot);
            }
        }
        slots
    }

    pub fn reach(&self, deed: &Deed) -> Slots {
        if deed.is_side_wide() {
            self.standing_members(side_of(deed.target))
        } else {
            Slots::one(deed.target)
        }
    }

    pub fn reach_with_fallen(&self, deed: &Deed) -> Slots {
        if deed.is_side_wide() {
            self.side_members(side_of(deed.target))
        } else {
            Slots::one(deed.target)
        }
    }

    pub fn wields_group_weapon(&self, slot: u8) -> bool {
        GROUP_WEAPONS.contains(&self.fighter(slot).weapon)
    }

    pub fn skill_of(&self, actor: u8, skill_id: u8) -> Result<Skill, SimError> {
        let skill = self.rules.skill(skill_id)?;
        if !skill.swings_weapon() || !self.wields_group_weapon(actor) {
            return Ok(skill);
        }
        let swept = Skill {
            rule: skill.rule.map(Rule::swept),
            ..skill
        };
        if skill_id != SKILL_ATTACK {
            return Ok(swept);
        }
        Ok(Skill {
            scope: Scope::Side,
            spread: true,
            ..swept
        })
    }

    pub fn returned_skill(&self, returner: u8, skill: Skill) -> Result<Skill, SimError> {
        if skill.id == SKILL_ATTACK {
            self.skill_of(returner, SKILL_ATTACK)
        } else {
            self.rules.skill(skill.id)
        }
    }

    pub fn uses_enemy_column(&self, slot: u8) -> bool {
        self.state.mode.is_solo() && side_of(slot) == 1
    }

    pub fn advance(&self, deed: &mut Deed) {
        let (with_fallen, skipped) = match deed.skill.rule {
            Some(Rule::Revival(Revival::WholeSide)) => (true, Some(deed.actor)),
            Some(Rule::Revival(Revival::Prepared)) => (true, None),
            _ => (false, None),
        };
        deed.walking = true;
        deed.next = self
            .side_members(side_of(deed.target))
            .iter()
            .find(|&slot| {
                slot > deed.target
                    && Some(slot) != skipped
                    && (self.is_up(slot) || (with_fallen && self.fighter(slot).is_down()))
            });
    }

    pub fn gain(&mut self, slot: u8, effect: Effect, level: u8, turns: u8) -> Step {
        self.fighter_mut(slot).effects.set(effect, level, turns);
        self.log.push(LogEvent::EffectGained {
            target: slot,
            effect,
            level: self.fighter(slot).effects.level(effect),
        })
    }

    pub fn lose(&mut self, slot: u8, effect: Effect, cause: LossCause) -> Step {
        if !self.fighter_mut(slot).effects.clear(effect) {
            return Ok(());
        }
        if effect == Effect::PreparedRevival {
            self.fighter_mut(slot).marks.clear(Marks::REVIVAL_GRANTED);
        }
        self.log.push(LogEvent::EffectLost {
            target: slot,
            effect,
            cause,
        })
    }

    pub fn lose_all(&mut self, slot: u8, effects: &[Effect], cause: LossCause) -> Step {
        for &effect in effects {
            self.lose(slot, effect, cause)?;
        }
        Ok(())
    }

    pub fn miss(&mut self, target: u8, cause: MissCause) -> Step {
        self.log.push(LogEvent::Missed { target, cause })
    }

    pub fn reset_stage(&mut self, slot: u8, stat: StatKind) -> Step {
        if self.fighter(slot).stages.get(stat).level == 0 {
            self.fighter_mut(slot).clear_stage(stat);
            return Ok(());
        }
        self.fighter_mut(slot).clear_stage(stat);
        self.log.push(LogEvent::StageChanged {
            target: slot,
            stat,
            level: 0,
        })
    }

    pub fn drop_tension(&mut self, slot: u8) -> Step {
        let had = self.fighter(slot).tension != 0;
        self.fighter_mut(slot).drop_tension();
        if !had {
            return Ok(());
        }
        self.log.push(LogEvent::TensionChanged {
            target: slot,
            stage: 0,
        })
    }

    pub fn end_turn_of(&mut self, slot: u8) {
        self.fighter_mut(slot).marks.set(Marks::TURN_DONE);
    }

    pub fn wound(&mut self, slot: u8, amount: i16, source: ChangeSource, critical: bool) -> Step {
        let amount = amount.max(0).unsigned_abs();
        let fighter = self.fighter_mut(slot);
        fighter.hp = fighter.hp.saturating_sub(amount);
        fighter.marks.set(Marks::HURT);
        self.log.push(LogEvent::Damaged {
            target: slot,
            amount,
            source,
            critical,
        })
    }

    pub fn restore(&mut self, slot: u8, amount: i16, source: ChangeSource) -> Step {
        let amount = amount.max(0).unsigned_abs();
        let fighter = self.fighter_mut(slot);
        fighter.hp = fighter.hp.saturating_add(amount).min(fighter.max_hp);
        self.log.push(LogEvent::Healed {
            target: slot,
            amount,
            source,
        })
    }

    pub fn shift_mp(&mut self, slot: u8, delta: i16, source: ChangeSource) -> Step {
        let fighter = self.fighter_mut(slot);
        fighter.mp = fighter.mp.saturating_add_signed(delta).min(fighter.max_mp);
        self.log.push(LogEvent::MpChanged {
            target: slot,
            delta,
            source,
        })
    }

    pub fn drop_if_spent(&mut self, slot: u8) -> Step {
        if self.fighter(slot).hp != 0 || !self.is_up(slot) {
            return Ok(());
        }
        let fighter = self.fighter_mut(slot);
        fighter.standing = Standing::Down;
        fighter.reset_condition();
        self.log.push(LogEvent::Fainted { target: slot })?;
        self.dismiss_interceptor(slot)
    }
}
