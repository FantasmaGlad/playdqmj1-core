use crate::amount::{percent, saturate_i16};
use crate::deed::{Deed, HitKind};
use crate::engine::Engine;
use crate::family::Flow;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Doom {
    Plain,
    Sacrifice,
}

impl Doom {
    pub const fn from_formula(formula: u8) -> Self {
        if formula == 28 {
            Self::Sacrifice
        } else {
            Self::Plain
        }
    }
}

impl Engine<'_, '_> {
    pub fn doom(&mut self, deed: &mut Deed, doom: Doom) -> Flow {
        let target = deed.target;
        self.judge_doom(deed, doom, target);
        Flow::Resolve
    }

    pub fn mirror_doom(&mut self, deed: &mut Deed, doom: Doom) {
        let actor = deed.actor;
        self.judge_doom(deed, doom, actor);
    }

    fn judge_doom(&mut self, deed: &mut Deed, doom: Doom, slot: u8) {
        let target = deed.target;
        let doomed = self.succeeds(&deed.skill, target);
        let hp = self.fighter(target).hp;
        let spared = doomed && doom == Doom::Sacrifice && hp >= 2 && self.roll(100) < 50;
        let hit = deed.hit(slot);
        hit.amount = 0;
        if spared {
            hit.kind = HitKind::Damage;
            hit.amount = saturate_i16(percent(i32::from(hp), 99)).max(1);
            hit.landed = true;
        } else if doomed {
            hit.kind = HitKind::Death;
            hit.landed = true;
        } else {
            hit.refuse();
        }
    }
}
