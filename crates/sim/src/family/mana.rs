use crate::amount::saturate_i16;
use crate::deed::{Deed, HitKind};
use crate::engine::{Engine, Step};
use crate::family::{Flow, Rule};
use crate::report::ChangeSource;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mana {
    Give,
    Drain,
    Burn,
}

impl Mana {
    pub const fn from_formula(formula: u8) -> Self {
        match formula {
            60 => Self::Drain,
            152 => Self::Burn,
            _ => Self::Give,
        }
    }
}

impl Engine<'_, '_> {
    pub fn move_mana(&mut self, deed: &mut Deed, mana: Mana) -> Flow {
        let target = deed.target;
        self.weigh_mana(deed, mana, deed.actor, target);
        Flow::Resolve
    }

    pub fn mirror_mana(&mut self, deed: &mut Deed, mana: Mana) {
        let (actor, target) = (deed.actor, deed.target);
        if mana == Mana::Drain {
            deed.hit(actor).refuse();
            deed.hit(actor).amount = 0;
            return;
        }
        deed.hit(actor).refuse();
        self.weigh_mana(deed, mana, target, actor);
    }

    fn weigh_mana(&mut self, deed: &mut Deed, mana: Mana, wielder: u8, slot: u8) {
        let target = deed.target;
        if mana == Mana::Give {
            let missing = self.fighter(target).missing_mp();
            let spent = i32::from(deed.spent_mp);
            let hit = deed.hit(slot);
            hit.kind = HitKind::Heal;
            hit.amount = saturate_i16(spent.min(missing));
            hit.land();
            return;
        }
        if !self.succeeds(&deed.skill, target) {
            return;
        }
        let level = i32::from(self.fighter(wielder).level);
        let amount = if mana == Mana::Drain {
            level + 5 + self.roll_i32(6)
        } else {
            level + self.roll_i32(4)
        };
        let available = i32::from(self.fighter(target).mp);
        let hit = deed.hit(slot);
        hit.kind = HitKind::Damage;
        hit.amount = saturate_i16(amount.min(available));
        hit.land();
    }

    pub fn apply_mana(&mut self, deed: &mut Deed) -> Step {
        for slot in self.reach_with_fallen(deed).iter() {
            if !deed.seen(slot).turned {
                self.settle_mana(deed, slot, slot)?;
            }
        }
        Ok(())
    }

    pub fn settle_mirrored_mana(&mut self, deed: &mut Deed) -> Step {
        if deed.seen(deed.actor).turned {
            self.settle_mana(deed, deed.actor, deed.target)?;
        }
        Ok(())
    }

    fn settle_mana(&mut self, deed: &Deed, slot: u8, target: u8) -> Step {
        let hit = deed.seen(slot);
        match hit.kind {
            HitKind::Damage if hit.amount != 0 => self.shift_mp(target, -hit.amount, deed.source),
            HitKind::Heal if hit.amount != 0 => self.shift_mp(target, hit.amount, deed.source),
            _ => Ok(()),
        }
    }

    pub fn collect_drained_mana(&mut self, deed: &Deed) -> Step {
        if !deed.skill.is(Rule::Mana(Mana::Drain)) {
            return Ok(());
        }
        let hit = deed.seen(deed.target);
        if hit.turned || hit.amount == 0 {
            return Ok(());
        }
        self.shift_mp(deed.actor, hit.amount, ChangeSource::Absorption)
    }
}
