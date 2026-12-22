use crate::amount::{capped, percent, saturate_i16, staged, tenth_up};
use crate::deed::{Deed, HitKind};
use crate::effects::Effect;
use crate::engine::Engine;
use crate::error::SimError;
use crate::family::gamble::can_be_critical;
use crate::fighter::Marks;
use crate::skill::{Flags, Skill, WeaponFlags};
use crate::spec::Traits;
use crate::state::{StatKind, side_of};

const TENSION: [[i32; 5]; 2] = [[100, 170, 300, 500, 750], [100, 150, 250, 350, 500]];
const ORDINARY: [i32; 8] = [150, 100, 75, 50, 25, 0, 100, 100];
const BODILY: [i32; 8] = [210, 100, 85, 60, 35, 0, 100, 100];
const FORTIFIED: [i32; 8] = [100, 75, 50, 25, 0, 0, 100, 100];
const WEAKENED: [i32; 8] = [250, 150, 100, 75, 50, 10, 50, 50];
pub(crate) const REFLECTING_TIER: u8 = 6;
pub(crate) const ABSORBING_TIER: u8 = 7;
const HEALING_ADEPT_SKILLS: core::ops::RangeInclusive<u8> = 32..=36;
const FAMILY_BONUS: [i32; 4] = [1_125, 1_250, 1_500, 1_750];
const LETHAL_WEAPONS: [(u8, u32); 2] = [(118, 8), (123, 16)];
const LETHAL_WEAPON_SKILL: u8 = 29;
const METAL_PIERCING_SKILL: u8 = 98;

pub(crate) fn resistance_rate(category: u8, shift: usize, tier: u8) -> Option<i32> {
    let table = match (category, shift) {
        (7, _) | (5 | 6, 0) => &FORTIFIED,
        (8, _) | (5 | 6, 2) => &WEAKENED,
        (5, _) => &ORDINARY,
        (6, _) => &BODILY,
        _ => return None,
    };
    table.get(usize::from(tier)).copied()
}

fn favoured_families(weapon: u8) -> Option<(&'static [u8], usize)> {
    Some(match weapon {
        97 => (&[6], 0),
        138 => (&[6], 2),
        143 => (&[6], 3),
        81 | 99 => (&[7], 0),
        84 => (&[7], 1),
        88 => (&[7], 2),
        91 => (&[7], 3),
        82 | 101 => (&[2], 0),
        85 => (&[2], 1),
        89 => (&[2], 2),
        92 => (&[2], 3),
        95 => (&[1], 0),
        96 => (&[3], 0),
        98 => (&[5], 0),
        100 => (&[4], 0),
        106 => (&[3, 4], 0),
        108 => (&[3, 4], 1),
        111 => (&[3, 4], 2),
        113 => (&[3, 4], 3),
        116 => (&[1, 5], 1),
        121 => (&[1, 5], 3),
        _ => return None,
    })
}

const fn metal_weapon_bonus(weapon: u8) -> i32 {
    match weapon {
        86 | 136 => 1,
        141 => 2,
        94 => 3,
        _ => 0,
    }
}

pub(crate) fn physical_span(attack: u16, defense: u16) -> Option<i32> {
    let attack = i32::from(attack);
    let half = i32::from(defense >> 1);
    let gap = attack - half;
    let base = gap >> 1;
    (base >= 1 && base > attack >> 4 && half < attack).then_some(gap)
}

impl Engine<'_, '_> {
    pub fn physical_roll(&mut self, actor: u8, target: u8) -> i32 {
        let attack = self.fighter(actor).current.attack;
        let defense = self.fighter(target).current.defense;
        let half = i32::from(defense >> 1);
        if (i32::from(attack) - half) >> 1 < 1 {
            return i32::from(self.draw() & 1 == 1);
        }
        let Some(gap) = physical_span(attack, defense) else {
            return self.roll_i32(i32::from(attack >> 4));
        };
        let spread = self.roll_i32(gap >> 4);
        let fine = self.roll_i32(3);
        (gap >> 1) + spread - (gap >> 5) + fine - 1
    }

    pub fn adept_bonus(&self, actor: u8, skill: &Skill, amount: i32) -> i32 {
        let traits = self.fighter(actor).traits;
        let mut amount = amount;
        if HEALING_ADEPT_SKILLS.contains(&skill.id) && traits.has(Traits::BREATH_ADEPT) {
            amount += tenth_up(amount);
        }
        if traits.is_element_adept(skill.element) {
            amount += tenth_up(amount);
        }
        amount
    }

    pub fn tension_bonus(
        &self,
        raiser: u8,
        target: u8,
        skill: &Skill,
        side: usize,
        amount: i32,
    ) -> i32 {
        let raiser = self.fighter(raiser);
        let stage = raiser.tension;
        if !skill.uses_tension || self.fighter(target).traits.has(Traits::METAL_BODY) || stage == 0
        {
            return amount;
        }
        let row = if self.state.mode.is_solo() { side } else { 0 };
        let rate = TENSION[row][usize::from(stage).min(4)];
        let mut scaled = percent(amount, rate);
        if skill.level_bonus {
            scaled += (i32::from(raiser.level) / 5 + 1) * i32::from(stage);
        }
        capped(scaled, skill.cap)
    }

    pub fn spend_tension(&mut self, actor: u8, skill: &Skill) {
        let fighter = self.fighter_mut(actor);
        if skill.uses_tension && fighter.tension != 0 {
            fighter.marks.set(Marks::TENSION_SPENT);
        }
    }

    pub fn weapon_bonus(
        &mut self,
        deed: &mut Deed,
        actor: u8,
        target: u8,
        slot: u8,
        amount: i32,
    ) -> Result<i32, SimError> {
        let skill = deed.skill;
        if !skill.has(Flags::PHYSICAL) || !skill.weapon_has(WeaponFlags::ACTIVE) {
            return Ok(amount);
        }
        let weapon = self.fighter(actor).weapon;
        if let Some((families, rank)) = favoured_families(weapon) {
            let favoured = skill.weapon_has(WeaponFlags::FAMILY)
                && families.contains(&self.fighter(target).family);
            return Ok(if favoured {
                amount * FAMILY_BONUS[rank] / 1_000
            } else {
                amount
            });
        }
        let Some((_, threshold)) = LETHAL_WEAPONS.iter().find(|(id, _)| *id == weapon) else {
            return Ok(amount);
        };
        if self.draw() & 0xFF >= *threshold {
            return Ok(amount);
        }
        let lethal = self.rules.skill(LETHAL_WEAPON_SKILL)?;
        if !self.succeeds_aimed(&lethal, target, deed.target) {
            return Ok(amount);
        }
        let hit = deed.hit(slot);
        hit.kind = HitKind::Death;
        hit.landed = true;
        Ok(0)
    }

    pub fn physical_blow(
        &mut self,
        deed: &mut Deed,
        target: u8,
        armed: bool,
    ) -> Result<i32, SimError> {
        let (actor, skill) = (deed.actor, deed.skill);
        let raw = self.physical_roll(actor, target);
        let raw = self.adept_bonus(actor, &skill, raw);
        let mut amount = self.tension_bonus(actor, target, &skill, side_of(actor), raw);
        self.spend_tension(actor, &skill);
        if armed {
            amount = self.weapon_bonus(deed, actor, target, target, amount)?;
        }
        Ok(capped(amount, skill.cap))
    }

    pub fn resisted_answer(&self, target: u8, skill: &Skill, amount: i32) -> i32 {
        let tier = self.fighter(target).resistance(skill.element);
        let resistible = matches!(self.category(skill, target), 5..=8);
        if resistible && matches!(tier, REFLECTING_TIER | ABSORBING_TIER) {
            return 0;
        }
        self.resisted(target, skill, amount)
    }

    pub fn resisted(&self, target: u8, skill: &Skill, amount: i32) -> i32 {
        self.resisted_aimed(target, skill, amount, target)
    }

    pub fn resisted_aimed(&self, target: u8, skill: &Skill, amount: i32, aimed: u8) -> i32 {
        let tier = self.fighter(target).resistance(skill.element);
        let shift = self.resistance_shift(target);
        resistance_rate(self.category(skill, aimed), shift, tier)
            .map_or(amount, |rate| percent(amount, rate))
    }

    pub fn resist_into(&self, deed: &mut Deed, judge: u8, slot: u8) {
        let skill = deed.skill;
        let amount = i32::from(deed.seen(slot).amount);
        let tier = self.fighter(judge).resistance(skill.element);
        if matches!(self.category(&skill, judge), 5..=8) {
            match tier {
                ABSORBING_TIER => deed.hit(judge).kind = HitKind::Absorb,
                REFLECTING_TIER => deed.hit(judge).turned = true,
                _ => {}
            }
        }
        deed.hit(slot).amount = saturate_i16(self.resisted(judge, &skill, amount));
    }

    pub fn strike_hit(&self, deed: &mut Deed, target: u8, amount: i32) {
        let hit = deed.hit(target);
        hit.kind = HitKind::Damage;
        hit.amount = saturate_i16(amount);
        self.resist_into(deed, target, target);
        deed.hit(target).land();
    }

    pub fn critical_blow(&mut self, deed: &mut Deed) -> Result<(), SimError> {
        let (actor, target, skill) = (deed.actor, deed.target, deed.skill);
        let attack = i32::from(self.fighter(actor).current.attack);
        let share = self.roll_i32(10) + 95;
        self.strike_hit(deed, target, percent(attack, share));
        if !skill.uses_tension {
            return Ok(());
        }
        let ordinary = self.physical_blow(deed, target, true)?;
        let floor = saturate_i16(percent(ordinary, 120));
        self.spend_tension(actor, &skill);
        let hit = deed.hit(target);
        hit.amount = hit.amount.max(floor);
        hit.land();
        Ok(())
    }

    pub fn amend(&mut self, deed: &mut Deed, slot: u8) -> Result<(), SimError> {
        if deed.seen(slot).kind == HitKind::Death {
            return Ok(());
        }
        let skill = deed.skill;
        let critical = self.marked(deed.actor, Marks::CRITICAL);
        let mut touched = false;
        if critical && can_be_critical(&skill) {
            self.critical_blow(deed)?;
            touched = true;
        }
        let shield = self.shield_bearer(deed, slot);
        touched |= self.soften(deed, slot, slot, shield, deed.actor, critical);
        if touched {
            let landed = deed.seen(slot).amount != 0;
            deed.hit(slot).landed = landed;
            deed.missed |= !landed;
        }
        Ok(())
    }

    fn shield_bearer(&self, deed: &Deed, slot: u8) -> u8 {
        self.interceptor_for(deed, slot).unwrap_or(slot)
    }

    pub fn soften(
        &self,
        deed: &mut Deed,
        slot: u8,
        victim: u8,
        shield: u8,
        striker: u8,
        critical: bool,
    ) -> bool {
        let skill = deed.skill;
        let mut amount = i32::from(deed.seen(slot).amount);
        let mut touched = false;
        let barrier = self.fighter(victim).effects.level(Effect::BreathBarrier);
        if skill.has(Flags::BARRED) && barrier != 0 {
            amount >>= barrier;
            touched = true;
        }
        if skill.has(Flags::ATTACK_STAGE) && !critical {
            amount = staged(
                amount,
                self.fighter(striker).stages.get(StatKind::Attack).level,
            );
            touched = true;
        }
        if skill.has(Flags::GUARDED) && self.has(shield, Effect::Guard) {
            amount >>= 1;
            touched = true;
        }
        if skill.has(Flags::BULWARKED) && self.has(shield, Effect::Bulwark) {
            amount /= 10;
            touched = true;
        }
        if skill.has(Flags::PHYSICAL) && !critical {
            let (next, changed) = self.against_metal(&skill, victim, striker, amount);
            amount = next;
            touched |= changed;
        }
        if skill.has(Flags::BRACED) && self.fighter(victim).tension >= 4 {
            amount = percent(amount, 70);
            touched = true;
        }
        let limited = capped(amount, skill.cap);
        deed.hit(slot).amount = saturate_i16(limited);
        touched || limited != amount
    }

    pub fn against_metal(
        &self,
        skill: &Skill,
        victim: u8,
        striker: u8,
        amount: i32,
    ) -> (i32, bool) {
        let mut amount = amount;
        let metal = self.fighter(victim).traits.has(Traits::METAL_BODY);
        let striker = self.fighter(striker);
        let mut touched = false;
        if metal {
            amount = amount / 3 + i32::from(amount % 3 != 0);
            touched = true;
        }
        if self.has(victim, Effect::Shroud) || self.marked(victim, Marks::WARD_HIT) {
            return (amount, touched);
        }
        let pierces = skill.weapon_has(WeaponFlags::METAL);
        let mut bonus = 0;
        if metal {
            if skill.weapon_has(WeaponFlags::ACTIVE) && pierces {
                bonus += metal_weapon_bonus(striker.weapon);
            }
            bonus += i32::from(skill.id == METAL_PIERCING_SKILL);
        }
        if striker.traits.has(Traits::METAL_HUNTER) && pierces {
            bonus += 1;
        }
        (amount + bonus, touched || bonus != 0)
    }
}
