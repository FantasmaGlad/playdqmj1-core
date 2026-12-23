use crate::deed::{Deed, Deflector, HitKind};
use crate::effects::Effect;
use crate::engine::{Engine, Slots, Step};
use crate::family::Rule;
use crate::family::ailment::Ailment;
use crate::family::rider::Rider;
use crate::fighter::Marks;
use crate::report::{ChangeSource, LogEvent, LossCause, SideEffect};
use crate::skill::{Flags, Scope};
use crate::state::side_of;

const RIDDEN: [(Effect, Ailment); 2] = [
    (Effect::Sleep, Ailment::Sleep),
    (Effect::Confusion, Ailment::Confusion),
];

impl Engine<'_, '_> {
    pub fn react(&mut self, deed: &mut Deed) -> Step {
        for (effect, ailment) in RIDDEN {
            self.wake(deed, effect, ailment)?;
        }
        if self.is_over() {
            return Ok(());
        }
        self.mark_turned(deed);
        if self.finds_reflection(deed) {
            self.reflect(deed)?;
        }
        self.collect_drained_mana(deed)?;
        if !self.is_over() {
            self.spend_deflector(deed)?;
        }
        Ok(())
    }

    fn wake(&mut self, deed: &Deed, effect: Effect, ailment: Ailment) -> Step {
        let target = deed.target;
        let rider = deed.skill.rule.and_then(Rule::rider);
        if !self.has(target, effect)
            || !self.is_up(target)
            || rider == Some(Rider::Ailment(ailment))
            || !deed.skill.has(Flags::WAKES)
            || !deed.seen(target).landed
        {
            return Ok(());
        }
        let mask = if self.uses_enemy_column(target) { 3 } else { 1 };
        if self.draw() & mask == 0 {
            self.lose(target, effect, LossCause::Hit)?;
            self.end_turn_of(target);
        }
        Ok(())
    }

    fn stops(&self, deed: &Deed, slot: u8) -> bool {
        (deed.skill.has(Flags::WARDED) && self.has(slot, Effect::ActionWard))
            || (deed.skill.has(Flags::SHROUDED) && self.has(slot, Effect::Shroud))
    }

    pub fn is_thrown_back(&self, deed: &Deed, slot: u8) -> bool {
        let hit = deed.seen(slot);
        !self.stops(deed, slot) && hit.kind != HitKind::Absorb && hit.turned
    }

    fn mark_turned(&self, deed: &mut Deed) {
        if !deed.strikes_group() {
            if deed.target != deed.actor {
                self.mark_turned_at(deed, deed.target);
            }
            return;
        }
        for slot in self.side_members(side_of(deed.target)).iter() {
            if !self.is_up(slot) || slot == deed.actor {
                continue;
            }
            if self.guards_against_breath(deed, slot).is_some() {
                let Some(guard) = self.interceptor_for(deed, slot) else {
                    continue;
                };
                if self.fighter(guard).hp != 0 {
                    for other in self.side_members(side_of(deed.target)).iter() {
                        deed.hit(other).turned = true;
                    }
                }
                return;
            }
            self.mark_turned_at(deed, slot);
        }
    }

    fn mark_turned_at(&self, deed: &mut Deed, slot: u8) {
        if self.guards_against_breath(deed, slot).is_some() {
            if let Some(guard) = self.interceptor_for(deed, slot) {
                deed.hit(slot).turned |= self.fighter(guard).hp != 0;
            }
            return;
        }
        let turned = if self.is_blown_back(deed, slot) {
            deed.is_last()
        } else {
            self.is_countered(deed, slot)
                || self.is_mirrored(deed, slot)
                || self.is_thrown_back(deed, slot)
        };
        if turned && self.fighter(slot).hp != 0 {
            deed.hit(slot).turned = true;
        }
    }

    fn finds_reflection(&self, deed: &mut Deed) -> bool {
        if !deed.strikes_group() {
            return deed.target != deed.actor && self.answers(deed, deed.target);
        }
        for slot in self.side_members(side_of(deed.target)).iter() {
            if slot != deed.actor && self.answers(deed, slot) {
                return true;
            }
        }
        false
    }

    fn answers(&self, deed: &mut Deed, slot: u8) -> bool {
        if self.guards_against_breath(deed, slot).is_some() {
            let ready = self.interceptor_for(deed, slot).is_some();
            if ready {
                deed.deflector = Deflector::Interceptor;
            }
            return ready;
        }
        if self.is_blown_back(deed, slot) {
            let last = deed.is_last();
            if last {
                deed.deflector = Deflector::Headwind;
            }
            return last;
        }
        if !self.is_up(deed.actor) {
            return false;
        }
        if self.is_countered(deed, slot) {
            deed.deflector = Deflector::None;
            return true;
        }
        if self.is_mirrored(deed, slot) {
            deed.deflector = Deflector::Mirror;
            return true;
        }
        if self.is_thrown_back(deed, slot) {
            deed.deflector = Deflector::None;
            return true;
        }
        false
    }

    fn reflect(&mut self, deed: &mut Deed) -> Step {
        let (actor, target) = (deed.actor, deed.target);
        let (walking, next, source) = (deed.walking, deed.next, deed.source);
        let skill = deed.skill;
        deed.skill = self.returned_skill(target, skill)?;
        deed.actor = target;
        deed.target = actor;
        deed.walking = false;
        deed.next = None;
        deed.reflecting = true;
        deed.source = ChangeSource::Reflection;
        self.log.push(LogEvent::Reflected {
            from: target,
            onto: actor,
        })?;
        self.mirror(deed)?;
        let slots = if deed.is_side_wide() {
            self.side_members(side_of(deed.actor))
        } else {
            Slots::one(deed.actor)
        };
        self.amend_reflected(deed, slots);
        self.apply_mirrored(deed)?;
        if slots
            .iter()
            .map(|slot| deed.seen(slot))
            .any(|hit| hit.landed && hit.turned)
        {
            self.drop_if_spent(actor)?;
        }
        self.ride(deed, deed.actor)?;
        deed.skill = skill;
        deed.actor = actor;
        deed.target = target;
        deed.walking = walking;
        deed.next = next;
        deed.reflecting = false;
        deed.missed = false;
        deed.source = source;
        if walking
            && next.is_some()
            && (deed.skill.scope == Scope::Each || deed.skill.rule.is_some_and(Rule::walks_side))
        {
            self.advance(deed);
        }
        Ok(())
    }

    fn amend_reflected(&self, deed: &mut Deed, slots: Slots) {
        let victim = deed.target;
        for slot in slots.iter() {
            if deed.seen(slot).kind == HitKind::Death {
                continue;
            }
            let critical = self.marked(slot, Marks::CRITICAL);
            if self.soften(deed, slot, victim, victim, slot, critical) {
                let landed = deed.seen(slot).amount != 0;
                deed.hit(slot).landed = landed;
                deed.missed |= !landed;
            }
        }
    }

    fn spend_deflector(&mut self, deed: &mut Deed) -> Step {
        let side = side_of(deed.target);
        let spent = if deed.strikes_group() {
            let mut slots = self.side_members(side).iter();
            slots.next().is_some_and(|slot| deed.seen(slot).turned)
        } else {
            deed.is_last()
        };
        match deed.deflector {
            Deflector::Headwind if spent => {
                if core::mem::take(&mut self.state.sides[side].headwind) {
                    self.log_side(side, SideEffect::Headwind, false)?;
                }
            }
            Deflector::Interceptor => deed.next = None,
            _ => {}
        }
        deed.deflector = Deflector::None;
        Ok(())
    }
}
