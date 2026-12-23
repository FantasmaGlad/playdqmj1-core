use super::plan::{Camp, Nursing, Thirst};
use super::search::is_soft;
use crate::effects::Effect;
use crate::engine::{Engine, Slots};
use crate::error::SimError;
use crate::estimate::Edge;
use crate::fighter::Fighter;
use crate::gate::mp_cost;
use crate::skill::Skill;
use crate::spec::Traits;
use crate::state::MAX_TEAM_SIZE;

const REVIVING_SKILLS: [u8; 2] = [39, 40];
const HEALING_SKILLS: [u8; 8] = [32, 33, 34, 35, 36, 164, 183, 188];
const SHARE_SCALE: i32 = 2_000;

#[derive(Debug, Clone, Copy, Default)]
struct Entry {
    slot: u8,
    first: i32,
    second: i32,
}

#[derive(Default)]
struct Ranking {
    entries: [Entry; MAX_TEAM_SIZE],
    len: usize,
}

impl Ranking {
    fn push(&mut self, slot: u8, first: i32, second: i32) {
        if let Some(entry) = self.entries.get_mut(self.len) {
            *entry = Entry {
                slot,
                first,
                second,
            };
            self.len += 1;
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct Patient {
    slot: u8,
    share: i32,
    revives: bool,
    heals: bool,
}

fn share(value: i32, total: u16) -> i32 {
    (value * SHARE_SCALE)
        .checked_div(i32::from(total))
        .unwrap_or(0)
}

fn knows_one_of(fighter: &Fighter, skills: &[u8]) -> bool {
    skills.iter().any(|&id| fighter.knows(id))
}

fn is_frailer(nursing: Nursing, fighter: &Fighter, held: &Fighter) -> bool {
    let hardiness = |one: &Fighter| match nursing {
        Nursing::Plain => 0,
        Nursing::Frail => i32::from(one.max_hp),
        Nursing::Exposed => i32::from(one.current.defense) + i32::from(one.hp) * 2,
    };
    hardiness(fighter) < hardiness(held)
}

impl Engine<'_, '_> {
    fn first_ranked(&mut self, mut ranking: Ranking, fallback: u8) -> u8 {
        let Ranking { entries, len } = &mut ranking;
        for i in 0..*len {
            for j in i..*len {
                let (held, rival) = (entries[i].first, entries[j].first);
                if rival < held || (rival == held && self.draw() & 1 == 1) {
                    entries.swap(i, j);
                }
            }
        }
        for i in 0..*len {
            for j in i..*len {
                if entries[j].second < entries[i].second {
                    entries.swap(i, j);
                }
            }
        }
        entries[..*len].first().map_or(fallback, |entry| entry.slot)
    }

    pub(super) fn hurtable(&mut self, slot: u8, skill: &Skill) -> Result<u8, SimError> {
        let foes = self.camp(slot, Camp::Foes);
        let mut hurt = Slots::default();
        for foe in foes.iter() {
            let least = self.estimate(slot, foe, skill, Edge::Low)?;
            if least > 0 || is_soft(self.fighter(foe)) {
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

    pub(super) fn weakest(
        &mut self,
        slot: u8,
        skill: &Skill,
        exposed: bool,
    ) -> Result<u8, SimError> {
        let foes = self.camp(slot, Camp::Foes);
        let mut ranking = Ranking::default();
        for pass in 0..3 {
            if ranking.len > 0 || (pass == 1 && !exposed) {
                continue;
            }
            for foe in foes.iter() {
                let least = if pass < 2 {
                    self.estimate(slot, foe, skill, Edge::Low)?
                } else {
                    0
                };
                let fighter = self.fighter(foe);
                let countered = exposed && fighter.has(Effect::PhysicalCounter);
                let reached = !countered && !fighter.has(Effect::Shroud);
                let hurt = least > 0 || is_soft(fighter);
                if (pass == 0 && reached && hurt) || (pass == 1 && reached) || pass == 2 {
                    let most = self.estimate(slot, foe, skill, Edge::High)?;
                    ranking.push(foe, i32::from(self.fighter(foe).hp) - most, 0);
                }
            }
        }
        Ok(self.first_ranked(ranking, slot))
    }

    pub(super) fn doomed(&mut self, slot: u8, skill: &Skill) -> u8 {
        let foes = self.camp(slot, Camp::Foes);
        let exposed = self.filtered(foes, |_, foe| !foe.has(Effect::Shroud) && is_soft(foe));
        let choices = if exposed.as_slice().is_empty() {
            foes
        } else {
            exposed
        };
        let mut ranking = Ranking::default();
        for foe in choices.iter() {
            let fighter = self.fighter(foe);
            let tier = i32::from(fighter.resistance(skill.element));
            ranking.push(foe, -i32::from(fighter.hp), tier);
        }
        self.first_ranked(ranking, slot)
    }

    pub(super) fn thirstiest(&mut self, slot: u8, thirst: Thirst) -> Result<u8, SimError> {
        let allies = self.camp(slot, Camp::Allies);
        let thirsty = self.filtered(allies, |_, ally| {
            ally.missing_mp() > 0
                && !ally.has(Effect::Shroud)
                && (thirst == Thirst::Lowest || !ally.has(Effect::SpellMirror))
        });
        let mut chosen = Slots::default();
        for ally in thirsty.iter() {
            if thirst == Thirst::Lowest || self.is_thirsty_caster(ally, thirst)? {
                chosen.push(ally);
            }
        }
        if chosen.as_slice().is_empty() && thirst == Thirst::Emptiest {
            chosen = thirsty;
        }
        if chosen.as_slice().is_empty() {
            chosen = Slots::one(slot);
        }
        let mut ranking = Ranking::default();
        for ally in chosen.iter() {
            let fighter = self.fighter(ally);
            let missing = fighter.missing_mp();
            if thirst == Thirst::Emptiest {
                ranking.push(ally, share(missing, fighter.max_mp), -missing);
            } else {
                ranking.push(ally, share(i32::from(fighter.mp), fighter.max_mp), 0);
            }
        }
        Ok(self.first_ranked(ranking, slot))
    }

    fn is_thirsty_caster(&self, slot: u8, thirst: Thirst) -> Result<bool, SimError> {
        let fighter = self.fighter(slot);
        let dazed = [
            Effect::Sleep,
            Effect::Pinned,
            Effect::Stun,
            Effect::Confusion,
        ];
        if fighter.has(Effect::Paralysis)
            || (thirst == Thirst::Emptiest && dazed.iter().any(|&effect| fighter.has(effect)))
        {
            return Ok(false);
        }
        self.knows_any(fighter, |skill| {
            skill.mp_cost < 0 || mp_cost(fighter, skill) != 0
        })
    }

    pub(super) fn most_wounded(&mut self, allies: Slots, nursing: Nursing) -> Option<u8> {
        let mirrored = |ally: &Fighter| ally.has(Effect::SpellMirror);
        let wounded = self.filtered(allies, |_, ally| {
            !ally.has(Effect::Shroud)
                && ally.missing_hp() > 0
                && (nursing == Nursing::Plain || !mirrored(ally))
        });
        let mirrors = self.filtered(allies, |_, ally| {
            nursing != Nursing::Plain && mirrored(ally)
        });
        let slots = [wounded, mirrors, allies]
            .into_iter()
            .find(|slots| !slots.as_slice().is_empty())?;
        let mut best: Option<Patient> = None;
        for slot in slots.iter() {
            let fighter = self.fighter(slot);
            let patient = Patient {
                slot,
                share: share(i32::from(fighter.hp), fighter.max_hp),
                revives: knows_one_of(fighter, &REVIVING_SKILLS),
                heals: knows_one_of(fighter, &HEALING_SKILLS),
            };
            let better = match best {
                None => true,
                Some(held) => self.comes_first(patient, held, nursing),
            };
            if better {
                best = Some(patient);
            }
        }
        best.map(|patient| patient.slot)
    }

    fn comes_first(&mut self, patient: Patient, held: Patient, nursing: Nursing) -> bool {
        if patient.share != held.share {
            return patient.share < held.share;
        }
        if patient.revives != held.revives {
            return patient.revives;
        }
        if patient.heals != held.heals {
            return patient.heals;
        }
        let (fighter, other) = (self.fighter(patient.slot), self.fighter(held.slot));
        let metal = |one: &Fighter| one.traits.has(Traits::METAL_BODY);
        let tosses = match (nursing, metal(other), metal(fighter)) {
            (Nursing::Plain, ..) | (_, true, true) => true,
            (_, true, false) => return true,
            (_, false, true) => false,
            (_, false, false) => is_frailer(nursing, fighter, other),
        };
        tosses && self.draw() & 1 == 1
    }

    pub(super) fn most_poisoned(&mut self, allies: Slots, share_first: bool) -> u8 {
        let sick = self.filtered(allies, |_, ally| {
            ally.has(Effect::Poison) && !ally.has(Effect::Shroud)
        });
        let mut best: Option<(u8, i32, i32)> = None;
        for slot in sick.iter() {
            let fighter = self.fighter(slot);
            let hp = i32::from(fighter.hp);
            let percent = hp * 100 / i32::from(fighter.max_hp).max(1);
            let (first, second) = if share_first {
                (percent, hp)
            } else {
                (hp, percent)
            };
            let venomous = fighter.effects.level(Effect::Poison) == 2;
            let better = match best {
                Some((_, least, _)) if first != least => first < least,
                Some((held, _, least)) => {
                    let mild = self.fighter(held).effects.level(Effect::Poison) == 1;
                    mild || venomous || second < least || (second == least && self.draw() & 1 == 1)
                }
                None => true,
            };
            if better {
                best = Some((slot, first, second));
            }
        }
        match best {
            Some((slot, ..)) => slot,
            None => self.someone(allies, allies),
        }
    }
}
