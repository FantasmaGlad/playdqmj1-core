use crate::effects::Effect;
use crate::engine::{Engine, Slots};
use crate::error::SimError;
use crate::estimate::Edge;
use crate::family::Rule;
use crate::family::cure::Cure;
use crate::family::gamble::Gamble;
use crate::family::level::LevelForce;
use crate::family::mana::Mana;
use crate::family::protection::Protection;
use crate::family::revival::Revival;
use crate::family::rider::Rider;
use crate::family::unique::Special;
use crate::fighter::Fighter;
use crate::skill::{Skill, TargetSide};
use crate::spec::Traits;
use crate::state::{MAX_SLOTS, side_of};

const CARELESS_STRIKES: [u8; 2] = [88, 234];
const METAL_HUNTING_STRIKE: u8 = 98;
const REVIVING_SKILLS: [u8; 2] = [39, 40];
const HEALING_SKILLS: [u8; 8] = [32, 33, 34, 35, 36, 164, 183, 188];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pick {
    Itself,
    FirstUp(usize),
    FirstPresent(usize),
    FirstOtherPresent,
    AnyoneElse,
    RandomUp(usize),
    MostWounded,
    LowestMana,
    RandomFallen,
    RandomPoisoned,
    Hurtable,
    Prey(Prey),
    Sturdiest,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Prey {
    Metal,
    Family(u8),
}

impl Prey {
    fn matches(self, fighter: &Fighter) -> bool {
        match self {
            Self::Metal => fighter.traits.has(Traits::METAL_BODY),
            Self::Family(family) => fighter.family == family,
        }
    }
}

fn choose(skill: &Skill, side: usize, wild: bool) -> Pick {
    let ally = skill.aim == TargetSide::Ally;
    match (skill.aim, skill.rule) {
        (TargetSide::Own, _) => Pick::Itself,
        (_, Some(Rule::Revival(Revival::WholeSide))) => Pick::FirstOtherPresent,
        (_, Some(Rule::Revival(Revival::Prepared) | Rule::Special(Special::PrepareRevival))) => {
            Pick::FirstPresent(side)
        }
        _ if skill.spread && !(wild && skill.swings_weapon()) => {
            Pick::FirstUp(if ally { side } else { 1 - side })
        }
        (TargetSide::Either, _) => Pick::AnyoneElse,
        (TargetSide::Ally, rule) => match rule {
            Some(Rule::Healing(_) | Rule::Protection(Protection::Regeneration)) => {
                Pick::MostWounded
            }
            Some(Rule::Mana(Mana::Give)) => Pick::LowestMana,
            Some(Rule::Revival(_)) => Pick::RandomFallen,
            Some(Rule::Cure(Cure::Venom)) => Pick::RandomPoisoned,
            _ => Pick::RandomUp(side),
        },
        (TargetSide::Foe, Some(Rule::Level(LevelForce::Swing { .. }))) => Pick::Hurtable,
        (TargetSide::Foe, _) if wild || CARELESS_STRIKES.contains(&skill.id) => {
            Pick::RandomUp(1 - side)
        }
        (TargetSide::Foe, Some(Rule::Gamble(Gamble::Reckless))) => Pick::Prey(Prey::Metal),
        (TargetSide::Foe, Some(Rule::Physical(blow))) => {
            if let Some(family) = blow.hunted_family {
                Pick::Prey(Prey::Family(family))
            } else if skill.id == METAL_HUNTING_STRIKE {
                Pick::Prey(Prey::Metal)
            } else if blow.rider.is_some_and(Rider::steals) {
                Pick::Sturdiest
            } else {
                Pick::Hurtable
            }
        }
        (TargetSide::Foe, _) => Pick::Hurtable,
    }
}

fn first_or(slots: Slots, fallback: u8) -> u8 {
    slots.iter().next().unwrap_or(fallback)
}

impl Engine<'_, '_> {
    pub fn pick_target(&mut self, slot: u8, skill: &Skill) -> Result<u8, SimError> {
        let side = side_of(slot);
        let foes = self.standing_members(1 - side);
        let allies = self.standing_members(side);
        Ok(match choose(skill, side, self.uses_enemy_column(slot)) {
            Pick::Itself => slot,
            Pick::FirstUp(side) => first_or(self.standing_members(side), slot),
            Pick::FirstPresent(side) => first_or(self.present_members(side), slot),
            Pick::FirstOtherPresent => {
                let others = self.filtered(self.present_members(side), |id, _| id != slot);
                first_or(others, slot)
            }
            Pick::AnyoneElse => {
                let mut everyone = Slots::default();
                for id in (0u8..).take(MAX_SLOTS) {
                    if self.is_up(id) && id != slot {
                        everyone.push(id);
                    }
                }
                self.random_or(everyone, slot)
            }
            Pick::RandomUp(side) => {
                let slots = if side == side_of(slot) { allies } else { foes };
                self.random_or(slots, slot)
            }
            Pick::MostWounded => self.most_wounded(allies, slot),
            Pick::LowestMana => self.lowest_mana(allies, slot),
            Pick::RandomFallen => {
                let fallen = self.filtered(self.side_members(side), |_, f| f.is_down());
                self.random_or(fallen, slot)
            }
            Pick::RandomPoisoned => {
                let sick = self.filtered(allies, |_, f| f.has(Effect::Poison));
                self.random_or(sick, slot)
            }
            Pick::Hurtable => self.hurtable(slot, skill, foes)?,
            Pick::Prey(prey) => self.best_prey(slot, skill, foes, prey)?,
            Pick::Sturdiest => self.sturdiest(slot, skill, foes)?,
        })
    }

    fn present_members(&self, side: usize) -> Slots {
        self.filtered(self.side_members(side), |_, fighter| {
            fighter.is_up() || fighter.is_down()
        })
    }

    fn filtered(&self, slots: Slots, keep: impl Fn(u8, &Fighter) -> bool) -> Slots {
        let mut kept = Slots::default();
        for slot in slots.iter() {
            if keep(slot, self.fighter(slot)) {
                kept.push(slot);
            }
        }
        kept
    }

    fn random_or(&mut self, slots: Slots, fallback: u8) -> u8 {
        let choices = slots.as_slice();
        let count = u32::try_from(choices.len()).unwrap_or(1).max(1);
        let pick = usize::try_from(self.roll(count)).unwrap_or(0);
        choices.get(pick).copied().unwrap_or(fallback)
    }

    fn offers(&self, slot: u8, skills: &[u8]) -> bool {
        let fighter = self.fighter(slot);
        skills.iter().any(|&id| fighter.knows(id))
    }

    fn most_wounded(&mut self, allies: Slots, fallback: u8) -> u8 {
        let wounded = self.filtered(allies, |_, fighter| {
            !fighter.has(Effect::Shroud) && fighter.missing_hp() > 0
        });
        let slots = if wounded.as_slice().is_empty() {
            allies
        } else {
            wounded
        };
        let mut best: Option<(u8, u32, bool, bool)> = None;
        for slot in slots.iter() {
            let fighter = self.fighter(slot);
            let share = u32::from(fighter.hp) * 2_000 / u32::from(fighter.max_hp).max(1);
            let revives = self.offers(slot, &REVIVING_SKILLS);
            let heals = self.offers(slot, &HEALING_SKILLS);
            let better = match best {
                None => true,
                Some((_, least, ..)) if share != least => share < least,
                Some((_, _, had_revival, _)) if had_revival != revives => revives,
                Some((_, _, _, had_healing)) if had_healing != heals => heals,
                Some(_) => self.draw() & 1 == 1,
            };
            if better {
                best = Some((slot, share, revives, heals));
            }
        }
        best.map_or(fallback, |(slot, ..)| slot)
    }

    fn lowest_mana(&mut self, allies: Slots, fallback: u8) -> u8 {
        let thirsty = self.filtered(allies, |_, fighter| {
            !fighter.has(Effect::Shroud) && fighter.missing_mp() > 0
        });
        let thirsty = if thirsty.as_slice().is_empty() {
            Slots::one(fallback)
        } else {
            thirsty
        };
        let mut ranked = [(0u8, 0u32); MAX_SLOTS];
        let count = thirsty.as_slice().len();
        for (entry, slot) in ranked.iter_mut().zip(thirsty.iter()) {
            let fighter = self.fighter(slot);
            let share = u32::from(fighter.mp) * 2_000 / u32::from(fighter.max_mp).max(1);
            *entry = (slot, share);
        }
        for i in 0..count {
            for j in i..count {
                if ranked[j].1 < ranked[i].1 || (ranked[j].1 == ranked[i].1 && self.draw() & 1 == 1)
                {
                    ranked.swap(i, j);
                }
            }
        }
        ranked[0].0
    }

    fn hurtable(&mut self, slot: u8, skill: &Skill, foes: Slots) -> Result<u8, SimError> {
        let mut hurt = Slots::default();
        for foe in foes.iter() {
            let least = self.estimate(slot, foe, skill, Edge::Low)?;
            let metal = self.fighter(foe).traits.has(Traits::METAL_BODY);
            if !metal || least > 0 || self.has(foe, Effect::WeakenedResistance) {
                hurt.push(foe);
            }
        }
        let choices = if hurt.as_slice().is_empty() {
            foes
        } else {
            hurt
        };
        Ok(self.random_or(choices, slot))
    }

    fn remaining_hp(&mut self, slot: u8, foe: u8, skill: &Skill) -> Result<i32, SimError> {
        let most = self.estimate(slot, foe, skill, Edge::High)?;
        Ok((i32::from(self.fighter(foe).hp) - most).max(0))
    }

    fn is_exposed_prey(&self, foe: u8, pass: u8) -> bool {
        let shrouded = self.has(foe, Effect::Shroud);
        let countering = self.has(foe, Effect::PhysicalCounter);
        match pass {
            0 => !shrouded && !countering,
            1 => !countering,
            _ => !shrouded,
        }
    }

    fn best_prey(
        &mut self,
        slot: u8,
        skill: &Skill,
        foes: Slots,
        prey: Prey,
    ) -> Result<u8, SimError> {
        for pass in 0..3 {
            let chosen = if pass == 0 || prey == Prey::Metal {
                self.hunt(slot, skill, foes, prey, pass)?
            } else {
                self.coin_pick(foes, |engine, foe| engine.is_exposed_prey(foe, pass))
            };
            if let Some(foe) = chosen {
                return Ok(foe);
            }
        }
        Ok(first_or(foes, slot))
    }

    fn hunt(
        &mut self,
        slot: u8,
        skill: &Skill,
        foes: Slots,
        prey: Prey,
        pass: u8,
    ) -> Result<Option<u8>, SimError> {
        let (mut best, mut least, mut found) = (None, 0, false);
        for foe in foes.iter() {
            let left = self.remaining_hp(slot, foe, skill)?;
            if !self.is_exposed_prey(foe, pass) {
                continue;
            }
            let wanted = prey.matches(self.fighter(foe));
            let mut better = best.is_none();
            if wanted || !found {
                better |= left < least || (wanted && !found);
                if left == least {
                    better |= self.draw() & 1 == 1;
                }
            }
            if better {
                best = Some(foe);
                least = left;
                found |= wanted;
            }
        }
        Ok(best)
    }

    fn coin_pick(&mut self, foes: Slots, keep: impl Fn(&Self, u8) -> bool) -> Option<u8> {
        let mut best = None;
        for foe in foes.iter() {
            if keep(self, foe) && (self.draw() & 1 == 1 || best.is_none()) {
                best = Some(foe);
            }
        }
        best
    }

    fn sturdiest(&mut self, slot: u8, skill: &Skill, foes: Slots) -> Result<u8, SimError> {
        let mut best: Option<(u8, i32)> = None;
        for foe in foes.iter() {
            let left = self.remaining_hp(slot, foe, skill)?;
            let least = self.estimate(slot, foe, skill, Edge::Low)?;
            if !self.is_exposed_prey(foe, 0) || least < 0 {
                continue;
            }
            let better = match best {
                None => true,
                Some((_, most)) if most == left => self.draw() & 1 == 1,
                Some((_, most)) => most < left,
            };
            if better {
                best = Some((foe, left));
            }
        }
        if let Some((foe, _)) = best {
            return Ok(foe);
        }
        Ok(self
            .coin_pick(foes, |engine, foe| engine.has(foe, Effect::Shroud))
            .or_else(|| {
                self.coin_pick(foes, |engine, foe| engine.has(foe, Effect::PhysicalCounter))
            })
            .unwrap_or_else(|| first_or(foes, slot)))
    }
}
