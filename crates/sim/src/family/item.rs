use crate::amount::saturate_i16;
use crate::chance::Lasting;
use crate::effects::Effect;
use crate::engine::{Engine, Slots, Step};
use crate::error::SimError;
use crate::family::cure::Cure;
use crate::report::{ChangeSource, LogEvent, LossCause, MissCause};
use crate::rules::Item;
use crate::skill::Scope;
use crate::state::{StatKind, side_of};

const SPELL_SEALING_SKILL: u8 = 64;
const ALWAYS_USED_UP: u8 = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ItemRule {
    Nothing,
    RestoreHp,
    RestoreMp,
    FillMp,
    Revive,
    Cure(Cure),
    SealSpells,
    RaiseAttack,
    Fortify { reaches_fallen: bool },
    RaiseBarrier { reaches_fallen: bool },
}

impl ItemRule {
    pub const fn from_formula(formula: u8) -> Option<Self> {
        Some(match formula {
            191 => Self::Nothing,
            192..=196 => Self::RestoreHp,
            197 | 198 => Self::RestoreMp,
            199 => Self::FillMp,
            200 => Self::Revive,
            39 => Self::Cure(Cure::Venom),
            201 => Self::Cure(Cure::Paralysis),
            202 => Self::Cure(Cure::Everything),
            203 => Self::SealSpells,
            41 => Self::RaiseAttack,
            78 => Self::Fortify {
                reaches_fallen: true,
            },
            204 => Self::Fortify {
                reaches_fallen: false,
            },
            67 => Self::RaiseBarrier {
                reaches_fallen: true,
            },
            205 => Self::RaiseBarrier {
                reaches_fallen: false,
            },
            _ => return None,
        })
    }

    const fn is_wasted_on_fallen(self) -> bool {
        matches!(
            self,
            Self::RaiseAttack
                | Self::Fortify {
                    reaches_fallen: true
                }
                | Self::RaiseBarrier {
                    reaches_fallen: true
                }
        )
    }
}

impl Engine<'_, '_> {
    pub fn use_item(&mut self, user: u8, target: u8, item: Item) -> Step {
        let side = side_of(user);
        let slots = self.item_reach(target, item.scope);
        let consumed = self.item_order(user, target, item, slots)?;
        self.log.push(LogEvent::ItemUsed {
            actor: user,
            item_id: item.id,
            consumed,
        })?;
        if consumed {
            self.state.sides[side].items.take_one(item.id);
        }
        self.state.trail.actor = user;
        self.state.trail.skill = item.id;
        Ok(())
    }

    fn item_reach(&self, target: u8, scope: Scope) -> Slots {
        if scope == Scope::Side {
            return self.standing_members(side_of(target));
        }
        let mut slots = Slots::one(target);
        if scope == Scope::Each {
            for slot in self.standing_members(side_of(target)).iter() {
                if slot > target {
                    slots.push(slot);
                }
            }
        }
        slots
    }

    fn item_order(
        &mut self,
        user: u8,
        target: u8,
        item: Item,
        slots: Slots,
    ) -> Result<bool, SimError> {
        self.state.trail.target = target;
        let mut landed = false;
        for slot in slots.iter() {
            if item.scope == Scope::Each {
                if slot != target && !self.is_up(slot) {
                    continue;
                }
                self.state.trail.target = slot;
            }
            if self.spend_item(slot, item)? {
                landed = true;
            } else {
                self.miss(slot, MissCause::NoEffect)?;
            }
            if landed && item.scope != Scope::Side {
                self.drop_spent_members(slot, item.scope)?;
                landed = false;
            }
        }
        if landed {
            self.drop_spent_members(target, item.scope)?;
        }
        Ok(!self.uses_enemy_column(user)
            && item.use_up_chance != 0
            && (item.use_up_chance == ALWAYS_USED_UP
                || self.roll(100) < u32::from(item.use_up_chance)))
    }

    fn spend_item(&mut self, target: u8, item: Item) -> Result<bool, SimError> {
        let fighter = self.fighter(target);
        let up = fighter.is_up();
        let (wounds, thirst) = (fighter.missing_hp(), fighter.missing_mp());
        match item.rule {
            ItemRule::RestoreHp if up => {
                let amount = self.item_roll(item).min(wounds);
                self.restore_if_any(target, amount)
            }
            ItemRule::RestoreMp if up => {
                let amount = self.item_roll(item).min(thirst);
                self.refill_if_any(target, amount)
            }
            ItemRule::FillMp if up => self.refill_if_any(target, thirst),
            ItemRule::Nothing | ItemRule::RestoreHp | ItemRule::RestoreMp | ItemRule::FillMp => {
                Ok(false)
            }
            ItemRule::Revive => {
                let half = i32::from(self.fighter(target).max_hp) * 50 / 100 + 1;
                if !self.fighter(target).is_fallen() {
                    return Ok(false);
                }
                self.raise_fallen(target, saturate_i16(half), ChangeSource::Action)?;
                Ok(true)
            }
            ItemRule::Cure(cure) => self.cure_by_item(target, cure),
            _ => self.strengthen_by_item(target, item, up),
        }
    }

    fn drop_spent_members(&mut self, target: u8, scope: Scope) -> Step {
        let slots = if scope == Scope::Single {
            Slots::one(target)
        } else {
            self.standing_members(side_of(target))
        };
        for slot in slots.iter() {
            self.drop_if_spent(slot)?;
        }
        Ok(())
    }

    fn item_roll(&mut self, item: Item) -> i32 {
        let (low, high) = (i32::from(item.min_effect), i32::from(item.max_effect));
        low + self.roll_i32(high - low + 1)
    }

    fn restore_if_any(&mut self, target: u8, amount: i32) -> Result<bool, SimError> {
        if amount > 0 {
            self.restore(target, saturate_i16(amount), ChangeSource::Action)?;
        }
        Ok(amount > 0)
    }

    fn refill_if_any(&mut self, target: u8, amount: i32) -> Result<bool, SimError> {
        if amount > 0 {
            self.shift_mp(target, saturate_i16(amount), ChangeSource::Action)?;
        }
        Ok(amount > 0)
    }

    fn cure_by_item(&mut self, target: u8, cure: Cure) -> Result<bool, SimError> {
        let effects = cure.effects();
        let sick = effects.iter().any(|&effect| self.has(target, effect));
        if !sick || (cure != Cure::Venom && !self.is_up(target)) {
            return Ok(false);
        }
        let freed = effects
            .iter()
            .any(|&effect| effect != Effect::Poison && self.has(target, effect));
        if freed {
            self.end_turn_of(target);
        }
        self.lose_all(target, effects, LossCause::Cured)?;
        Ok(true)
    }

    fn strengthen_by_item(&mut self, target: u8, item: Item, up: bool) -> Result<bool, SimError> {
        if !up {
            let wasted = item.rule.is_wasted_on_fallen();
            if wasted {
                self.draw();
            }
            return Ok(wasted);
        }
        match item.rule {
            ItemRule::RaiseAttack => {
                let level = self.fighter(target).stages.get(StatKind::Attack).level;
                self.set_stage(target, StatKind::Attack, (level + 2).min(2), false)?;
            }
            ItemRule::SealSpells => {
                let skill = self.rules.skill(SPELL_SEALING_SKILL)?;
                if !self.succeeds(&skill, target) {
                    return Ok(false);
                }
                let turns = self.lasting(Lasting::LONG);
                self.gain(target, Effect::SpellSeal, 1, turns)?;
            }
            ItemRule::Fortify { .. } => {
                if self.has(target, Effect::WeakenedResistance) {
                    self.lose(target, Effect::WeakenedResistance, LossCause::Dispelled)?;
                } else {
                    let turns = self.lasting(Lasting::LONG);
                    self.gain(target, Effect::FortifiedResistance, 1, turns)?;
                }
            }
            ItemRule::RaiseBarrier { .. } => {
                let level = self.fighter(target).effects.level(Effect::BreathBarrier);
                let turns = self.lasting(Lasting::LONG);
                self.gain(target, Effect::BreathBarrier, (level + 1).min(2), turns)?;
            }
            _ => return Ok(false),
        }
        Ok(true)
    }
}
