use crate::amount::{capped, saturate_i16};
use crate::deed::{Deed, Hit, HitKind};
use crate::effects::Effect;
use crate::engine::{Engine, Step};
use crate::error::SimError;
use crate::events::ActionKind;
use crate::family::ailment::Ailment;
use crate::family::revival::seeks_fallen;
use crate::family::{Flow, Rule};
use crate::fighter::Marks;
use crate::gate::Gate;
use crate::report::{LogEvent, LostCause, MissCause};
use crate::rules::SKILL_ATTACK;
use crate::screen::Screen;
use crate::skill::{Flags, Skill};
use crate::state::{MAX_SLOTS, Trail, side_of};

pub(crate) const PREPARED_REVIVAL_SKILL: u8 = 244;

const ONCE_PER_TURN: [(u8, u8); 45] = [
    (5, 12),
    (14, 16),
    (29, 31),
    (34, 36),
    (38, 38),
    (41, 41),
    (43, 43),
    (45, 45),
    (47, 47),
    (49, 49),
    (51, 51),
    (53, 53),
    (55, 55),
    (57, 57),
    (59, 60),
    (62, 62),
    (65, 65),
    (68, 68),
    (72, 81),
    (83, 83),
    (85, 85),
    (87, 87),
    (89, 89),
    (91, 91),
    (93, 93),
    (95, 95),
    (97, 97),
    (101, 103),
    (105, 106),
    (124, 125),
    (127, 128),
    (130, 131),
    (133, 134),
    (136, 137),
    (139, 140),
    (142, 143),
    (145, 146),
    (151, 157),
    (160, 161),
    (163, 164),
    (166, 170),
    (175, 176),
    (178, 178),
    (182, 183),
    (190, 190),
];

fn is_once_per_turn(skill: u8) -> bool {
    ONCE_PER_TURN
        .iter()
        .any(|&(first, last)| (first..=last).contains(&skill))
}

impl Engine<'_, '_> {
    pub fn act(&mut self, slot: u8, target: u8, earlier: &[u8]) -> Step {
        for fighter in &mut self.state.fighters {
            fighter.marks.clear(Marks::SHROUD_HIT | Marks::MEMORIZED);
        }
        let ready = self.is_up(slot) && !self.marked(slot, Marks::TURN_DONE);
        if ready {
            self.state.trail.actor = slot;
        }
        if !ready || self.has(slot, Effect::Shroud) {
            self.end_turn_of(slot);
            return Ok(());
        }
        let mut target = target;
        match self.pass_gate(slot)? {
            Gate::Closed => {
                return self.finish(slot, None);
            }
            Gate::Bewildered => {
                let skill_id = self.bewildered_skill();
                self.chosen[usize::from(slot)] = skill_id;
                let skill = self.skill_of(slot, skill_id)?;
                target = self.pick_target(slot, &skill)?;
            }
            Gate::Open => {}
        }
        self.open_action(slot, target, earlier)
    }

    fn open_action(&mut self, slot: u8, target: u8, earlier: &[u8]) -> Step {
        let mut skill = self.skill_of(slot, self.chosen[usize::from(slot)])?;
        let mut target = target;
        self.state.trail = Trail {
            actor: slot,
            skill: skill.id,
            target,
        };
        let obstacle = self.obstacle(slot, &skill);
        if skill.id == PREPARED_REVIVAL_SKILL {
            self.grant_prepared_revival(slot, target);
        }
        if let Some(cause) = obstacle {
            if cause != LostCause::NotEnoughMp {
                let before = self.fighter(slot).mp;
                self.pay(slot, &skill);
                self.log_payment(slot, before)?;
            }
            self.log.push(LogEvent::ActionLost { actor: slot, cause })?;
            return self.finish(slot, None);
        }
        if self.repeats_an_ally(slot, &skill, earlier) {
            self.chosen[usize::from(slot)] = SKILL_ATTACK;
            skill = self.skill_of(slot, SKILL_ATTACK)?;
            target = self.pick_target(slot, &skill)?;
        }
        if self.fighter(target).is_up() == seeks_fallen(&skill) {
            target = self.pick_target(slot, &skill)?;
        }
        self.perform(slot, target, skill)
    }

    fn repeats_an_ally(&self, slot: u8, skill: &Skill, earlier: &[u8]) -> bool {
        self.uses_enemy_column(slot)
            && !skill.has(Flags::PRIORITY)
            && is_once_per_turn(skill.id)
            && earlier
                .iter()
                .any(|&other| side_of(other) == 1 && self.chosen[usize::from(other)] == skill.id)
    }

    fn perform(&mut self, slot: u8, target: u8, skill: Skill) -> Step {
        let mut deed = Deed::new(slot, target, skill);
        self.log.push(LogEvent::ActionStarted {
            actor: slot,
            target,
            kind: ActionKind::from_skill(skill.id),
        })?;
        self.arm_reckless(&deed);
        self.arm_critical(&deed);
        let before = self.fighter(slot).mp;
        deed.spent_mp = self.pay(slot, &skill);
        self.log_payment(slot, before)?;
        loop {
            self.resolve_target(&mut deed)?;
            match deed.next.filter(|_| deed.walking) {
                Some(next) => deed.target = next,
                None => break,
            }
        }
        self.state.trail = Trail {
            actor: slot,
            skill: skill.id,
            target: deed.target,
        };
        self.follow_up(&mut deed)?;
        self.finish(slot, Some(&deed))
    }

    fn resolve_target(&mut self, deed: &mut Deed) -> Step {
        match self.screen(deed)? {
            Screen::Blinded => return self.react(deed),
            Screen::Blocked => {
                self.complete(deed)?;
                return self.react(deed);
            }
            Screen::Clear => {}
        }
        match self.formula(deed)? {
            Flow::Finished => return Ok(()),
            Flow::Settled => {
                self.watch(deed)?;
                return self.react(deed);
            }
            Flow::Resolve => {}
        }
        for slot in self.reach_with_fallen(deed).iter() {
            self.amend(deed, slot)?;
        }
        let struck = self.reach(deed);
        self.apply(deed)?;
        self.log_failures(deed, struck.as_slice())?;
        self.mark_deaths(deed)?;
        self.complete(deed)?;
        self.react(deed)
    }

    pub fn formula(&mut self, deed: &mut Deed) -> Result<Flow, SimError> {
        deed.hits = [Hit::default(); MAX_SLOTS];
        let flow = self.compute(deed)?;
        self.settle(deed);
        Ok(flow)
    }

    fn settle(&mut self, deed: &mut Deed) {
        let skill = deed.skill;
        for slot in self.reach_with_fallen(deed).iter() {
            if self.turns_away(deed, slot) {
                deed.hit(slot).turned = true;
            }
            if !deed.seen(slot).landed {
                continue;
            }
            if skill.has(Flags::EXPOSED) && self.has(slot, Effect::Exposed) {
                let hit = deed.hit(slot);
                hit.amount = hit.amount.saturating_mul(2);
            }
            let warded = skill.has(Flags::WARDED)
                && self.has(slot, Effect::ActionWard)
                && self.fighter(slot).resistance(skill.element) < 6
                && self.interceptor_for(deed, slot).is_none();
            let shrouded = skill.has(Flags::SHROUDED) && self.has(slot, Effect::Shroud);
            if warded || shrouded {
                deed.hit(slot).cancel();
            }
        }
        if !deed.is_side_wide() {
            let hit = deed.hit(deed.target);
            hit.amount = saturate_i16(capped(i32::from(hit.amount), skill.cap));
        }
    }

    fn turns_away(&self, deed: &Deed, slot: u8) -> bool {
        if deed.reflecting || slot == deed.actor || self.interceptor_for(deed, slot).is_some() {
            return false;
        }
        let side = &self.state.sides[side_of(slot)];
        if (deed.skill.has(Flags::BREATH) && side.headwind)
            || self.is_countered(deed, slot)
            || self.is_mirrored(deed, slot)
        {
            return true;
        }
        let stopped = (deed.skill.has(Flags::WARDED) && self.has(slot, Effect::ActionWard))
            || (deed.skill.has(Flags::SHROUDED) && self.has(slot, Effect::Shroud));
        !stopped && deed.seen(slot).kind != HitKind::Absorb && deed.seen(slot).turned
    }

    fn mark_deaths(&mut self, deed: &Deed) -> Step {
        let wounded = self
            .reach_with_fallen(deed)
            .iter()
            .map(|slot| deed.seen(slot))
            .any(|hit| hit.landed && !hit.turned && hit.kind != HitKind::Absorb);
        if !wounded {
            return Ok(());
        }
        if deed.strikes_group() {
            for slot in self.side_members(side_of(deed.target)).iter() {
                let victim = self.interceptor_for(deed, deed.target).unwrap_or(slot);
                self.drop_if_spent(victim)?;
            }
            return Ok(());
        }
        let victim = self
            .interceptor_for(deed, deed.target)
            .unwrap_or(deed.target);
        self.drop_if_spent(victim)
    }

    fn complete(&mut self, deed: &Deed) -> Step {
        let target = deed.target;
        if deed.is_last() && !self.has(target, Effect::PhysicalCounter) {
            if deed.skill.id == SKILL_ATTACK {
                self.ride_attack_traits(deed)?;
            }
            self.ride(deed, target)?;
            if deed.skill.is(Rule::Ailment(Ailment::Pin)) {
                self.press_pinned(deed, target)?;
            }
            self.finish_dispel(deed)?;
        }
        if deed.is_last() || self.interceptor_for(deed, target).is_some() {
            self.watch(deed)?;
        }
        Ok(())
    }

    pub fn log_failures(&mut self, deed: &Deed, struck: &[u8]) -> Step {
        let Some(rule) = deed.skill.rule.filter(|rule| rule.judges_targets()) else {
            return Ok(());
        };
        for &slot in struck {
            let hit = deed.seen(slot);
            if hit.landed || hit.turned {
                continue;
            }
            let hopeless =
                self.fighter(slot).resistance(deed.skill.element) >= 5 && deed.skill.element != 0;
            let cause = if deed.skill.has(Flags::WARDED) && self.marked(slot, Marks::WARD_HIT) {
                MissCause::Warded
            } else if deed.skill.has(Flags::SHROUDED) && self.has(slot, Effect::Shroud) {
                MissCause::Shrouded
            } else if hopeless {
                MissCause::Immune
            } else if rule.can_fail() {
                MissCause::Failed
            } else {
                MissCause::NoEffect
            };
            self.miss(slot, cause)?;
        }
        Ok(())
    }
}
