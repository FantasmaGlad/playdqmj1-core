use crate::deed::{Deed, Deflector, HitKind};
use crate::engine::{Engine, Slots, Step};
use crate::family::gamble::can_be_critical;
use crate::fighter::{Marks, Standing};
use crate::report::{ChangeSource, LogEvent};
use crate::state::side_of;

impl Engine<'_, '_> {
    pub fn apply_vitality(&mut self, deed: &mut Deed) -> Step {
        for slot in self.reach_with_fallen(deed).iter() {
            if deed.seen(slot).turned {
                continue;
            }
            let victim = self.interceptor_for(deed, slot);
            if victim.is_some() {
                deed.deflector = Deflector::Interceptor;
                deed.next = None;
            }
            self.suffer(deed, slot, victim.unwrap_or(slot), false)?;
        }
        Ok(())
    }

    pub fn settle_mirrored_vitality(&mut self, deed: &Deed) -> Step {
        let slots = if deed.is_side_wide() {
            self.side_members(side_of(deed.actor))
        } else {
            Slots::one(deed.actor)
        };
        for slot in slots.iter() {
            if deed.seen(slot).turned {
                self.suffer(deed, slot, deed.target, true)?;
            }
        }
        Ok(())
    }

    fn suffer(&mut self, deed: &Deed, slot: u8, victim: u8, mirrored: bool) -> Step {
        let hit = deed.seen(slot);
        let empty = hit.amount == 0;
        match hit.kind {
            HitKind::None | HitKind::Change => Ok(()),
            HitKind::Damage | HitKind::Heal | HitKind::Absorb if empty => Ok(()),
            HitKind::Damage => {
                let critical = !mirrored
                    && deed.source == ChangeSource::Action
                    && self.marked(deed.actor, Marks::CRITICAL)
                    && can_be_critical(&deed.skill);
                self.wound(victim, hit.amount, deed.source, critical)
            }
            HitKind::Heal => self.restore(victim, hit.amount, deed.source),
            HitKind::Absorb => self.restore(victim, hit.amount, ChangeSource::Absorption),
            HitKind::Death => {
                if hit.landed {
                    let fallen = self.fighter_mut(victim);
                    fallen.hp = 0;
                    fallen.marks.set(Marks::HURT);
                }
                Ok(())
            }
            HitKind::Revive => {
                if mirrored && !self.fighter(victim).is_down() {
                    return Ok(());
                }
                self.raise_fallen(victim, hit.amount, deed.source)
            }
        }
    }

    pub fn raise_fallen(&mut self, slot: u8, amount: i16, source: ChangeSource) -> Step {
        let fighter = self.fighter_mut(slot);
        fighter.standing = Standing::Up;
        fighter.reset_condition();
        self.end_turn_of(slot);
        self.log.push(LogEvent::Revived { target: slot })?;
        self.restore(slot, amount, source)
    }
}
