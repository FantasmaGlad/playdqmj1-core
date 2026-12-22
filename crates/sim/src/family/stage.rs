use crate::chance::Lasting;
use crate::deed::{Deed, HitKind};
use crate::effects::{Effect, STAGE_LIMIT};
use crate::engine::{Engine, Step};
use crate::family::Flow;
use crate::fighter::MAX_ATTRIBUTE;
use crate::report::LogEvent;
use crate::state::StatKind;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StageShift {
    One { stat: StatKind, delta: i8 },
    CollapseAll,
}

pub(crate) const fn stage_lasting(stat: StatKind) -> Lasting {
    match stat {
        StatKind::Attack => Lasting::BRIEF,
        _ => Lasting::LONG,
    }
}

impl StageShift {
    pub fn from_formula(formula: u8) -> Option<Self> {
        if formula == 159 {
            return Some(Self::CollapseAll);
        }
        let index = formula.checked_sub(41).filter(|&index| index < 16)?;
        Some(Self::One {
            stat: StatKind::from_raw(index / 4)?,
            delta: [2, 1, -2, -1][usize::from(index % 4)],
        })
    }
}

impl Engine<'_, '_> {
    fn at_ceiling(&self, target: u8, stat: StatKind) -> bool {
        let current = &self.fighter(target).current;
        match stat {
            StatKind::Attack => false,
            StatKind::Defense => current.defense >= MAX_ATTRIBUTE,
            StatKind::Agility => current.agility >= MAX_ATTRIBUTE,
            StatKind::Wisdom => current.wisdom >= MAX_ATTRIBUTE,
        }
    }

    pub fn at_floor(&self, target: u8, stat: StatKind) -> bool {
        let current = &self.fighter(target).current;
        match stat {
            StatKind::Attack => false,
            StatKind::Defense => current.defense < 2,
            StatKind::Agility => current.agility == 0,
            StatKind::Wisdom => current.wisdom == 0,
        }
    }

    pub fn shift_stage(&mut self, deed: &mut Deed, shift: StageShift) -> Flow {
        let target = deed.target;
        self.weigh_stage(deed, shift, target);
        Flow::Resolve
    }

    pub fn mirror_stage(&mut self, deed: &mut Deed, shift: StageShift) {
        let actor = deed.actor;
        deed.hit(actor).refuse();
        self.weigh_stage(deed, shift, actor);
    }

    fn weigh_stage(&mut self, deed: &mut Deed, shift: StageShift, slot: u8) {
        let target = deed.target;
        let StageShift::One { stat, delta } = shift else {
            let landed = self.succeeds(&deed.skill, target);
            let hit = deed.hit(slot);
            hit.kind = HitKind::Change;
            hit.landed = landed;
            return;
        };
        if stat == StatKind::Defense && self.has(target, Effect::Pinned) {
            return;
        }
        let level = self.fighter(target).stages.get(stat).level;
        let stuck = if delta > 0 {
            level >= STAGE_LIMIT || self.at_ceiling(target, stat)
        } else {
            level <= -STAGE_LIMIT || self.at_floor(target, stat)
        };
        if delta < 0 && !self.succeeds(&deed.skill, target) {
            deed.hit(slot).refuse();
            return;
        }
        let bounded = (level + delta).clamp(-STAGE_LIMIT, STAGE_LIMIT) - level;
        let hit = deed.hit(slot);
        hit.kind = HitKind::Change;
        hit.amount = if stuck { 0 } else { i16::from(bounded) };
        hit.landed = true;
    }

    pub fn apply_stage(&mut self, deed: &mut Deed, shift: StageShift) -> Step {
        if deed.seen(deed.target).turned {
            return Ok(());
        }
        self.settle_stage(deed, shift, deed.target)
    }

    pub fn settle_stage(&mut self, deed: &Deed, shift: StageShift, proof: u8) -> Step {
        let hit = deed.seen(proof);
        let (target, own) = (deed.target, deed.actor == deed.target);
        match shift {
            StageShift::One { stat, .. } => {
                if hit.kind != HitKind::Change {
                    return Ok(());
                }
                let level = i16::from(self.fighter(target).stages.get(stat).level) + hit.amount;
                self.set_stage(target, stat, i8::try_from(level).unwrap_or(0), own)
            }
            StageShift::CollapseAll => {
                if !hit.landed {
                    return Ok(());
                }
                for &stat in StatKind::ALL {
                    self.set_stage(target, stat, -STAGE_LIMIT, own)?;
                }
                Ok(())
            }
        }
    }

    pub fn set_stage(&mut self, target: u8, stat: StatKind, level: i8, longer: bool) -> Step {
        let turns = if level == 0 {
            0
        } else {
            self.lasting(stage_lasting(stat)) + u8::from(longer)
        };
        let fighter = self.fighter_mut(target);
        fighter.stages.set(stat, level, turns);
        fighter.refresh(stat);
        self.log.push(LogEvent::StageChanged {
            target,
            stat,
            level,
        })
    }
}
