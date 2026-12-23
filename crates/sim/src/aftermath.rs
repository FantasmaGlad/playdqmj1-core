use crate::amount::saturate_i16;
use crate::deed::Deed;
use crate::effects::Effect;
use crate::engine::{Engine, Step};
use crate::family::Rule;
use crate::family::death::Doom;
use crate::family::gamble::{Gamble, heavy_wound, near_death};
use crate::family::physical::Aftermath;
use crate::family::revival::Revival;
use crate::fighter::Marks;
use crate::report::ChangeSource;
use crate::rules::SKILL_ATTACK;
use crate::skill::Flags;
use crate::spec::Traits;
use crate::state::side_of;

const POISED: [Effect; 7] = [
    Effect::Shroud,
    Effect::Pinned,
    Effect::Stun,
    Effect::SpellMirror,
    Effect::PreparedHealing,
    Effect::PreparedRevival,
    Effect::Guard,
];

impl Engine<'_, '_> {
    pub fn follow_up(&mut self, deed: &mut Deed) -> Step {
        let actor = deed.actor;
        let down = self.fighter(actor).is_down();
        let hp = self.fighter(actor).hp;
        match deed.skill.rule {
            Some(Rule::Gamble(Gamble::LifeForLife)) => {
                if deed.seen(deed.target).landed && !down {
                    self.recoil(actor, near_death(hp))?;
                }
                Ok(())
            }
            Some(Rule::Gamble(Gamble::SharedWound)) => {
                if !down {
                    self.recoil(actor, heavy_wound(hp))?;
                }
                Ok(())
            }
            Some(Rule::Physical(blow)) if blow.aftermath == Aftermath::Recoil => {
                let half = i32::from(deed.seen(deed.target).amount >> 1);
                if half != 0 && !down {
                    self.recoil(actor, half)?;
                }
                Ok(())
            }
            Some(Rule::Death(Doom::Sacrifice) | Rule::Revival(Revival::WholeSide)) => {
                self.fighter_mut(deed.target).marks.set(Marks::HURT);
                self.fighter_mut(actor).hp = 0;
                self.drop_if_spent(actor)
            }
            _ => self.riposte(deed),
        }
    }

    fn recoil(&mut self, slot: u8, amount: i32) -> Step {
        self.wound(slot, saturate_i16(amount), ChangeSource::Recoil, false)?;
        self.drop_if_spent(slot)
    }

    fn can_riposte(&self, deed: &Deed) -> bool {
        let target = deed.target;
        let fighter = self.fighter(target);
        let interceptor = self.state.sides[side_of(target)].interceptor;
        deed.skill.has(Flags::RIPOSTED)
            && !(deed.skill.id == SKILL_ATTACK && self.wields_group_weapon(deed.actor))
            && fighter.traits.has(Traits::RIPOSTE)
            && fighter.is_up()
            && deed.seen(target).landed
            && !fighter.is_dazed()
            && !POISED.iter().any(|&effect| fighter.has(effect))
            && !fighter.has(Effect::PhysicalCounter)
            && !fighter.has(Effect::Bulwark)
            && !fighter.marks.has(Marks::WARD_HIT | Marks::MEMORIZED)
            && interceptor != Some(target)
    }

    fn riposte(&mut self, deed: &mut Deed) -> Step {
        if !self.can_riposte(deed) {
            return Ok(());
        }
        let (actor, target) = (deed.actor, deed.target);
        self.fighter_mut(target).marks.clear(Marks::CRITICAL);
        let mut answer = Deed::new(target, actor, self.skill_of(target, SKILL_ATTACK)?);
        answer.source = ChangeSource::Riposte;
        answer.missed = deed.missed;
        self.formula(&mut answer)?;
        self.amend(&mut answer, actor)?;
        answer.hit(actor).turned = false;
        self.apply(&mut answer)?;
        self.log_failures(&answer, &[actor])?;
        self.drop_if_spent(actor)?;
        self.drop_tension(target)?;
        Ok(())
    }
}
