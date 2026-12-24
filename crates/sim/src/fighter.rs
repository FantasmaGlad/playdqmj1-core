use crate::ai::Scripted;
use crate::digest::Fnv1a64;
use crate::effects::{Effect, EffectSet, StageSet};
use crate::spec::{FighterSpec, MAX_KNOWN_SKILLS, SkillList, Traits};
use crate::state::{RESISTANCE_COUNT, StatKind};

pub const MAX_TENSION: u8 = 4;
pub(crate) const MAX_ATTRIBUTE: u16 = 999;
const RESISTANT_TIER: u8 = 5;
const BREATH_ELEMENTS: [u8; 2] = [11, 12];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub(crate) enum Standing {
    #[default]
    Absent,
    Up,
    Down,
    Gone,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Marks(u8);

impl Marks {
    pub const CRITICAL: u8 = 1;
    pub const WARD_HIT: u8 = 1 << 1;
    pub const SHROUD_HIT: u8 = 1 << 2;
    pub const TENSION_SPENT: u8 = 1 << 3;
    pub const MEMORIZED: u8 = 1 << 4;
    pub const REVIVAL_GRANTED: u8 = 1 << 5;
    pub const TURN_DONE: u8 = 1 << 6;
    pub const HURT: u8 = 1 << 7;

    pub const fn has(self, mark: u8) -> bool {
        self.0 & mark != 0
    }

    pub const fn set(&mut self, mark: u8) {
        self.0 |= mark;
    }

    pub const fn clear(&mut self, mark: u8) {
        self.0 &= !mark;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Attributes {
    pub attack: u16,
    pub defense: u16,
    pub agility: u16,
    pub wisdom: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Fighter {
    pub standing: Standing,
    pub species_id: u16,
    pub family: u8,
    pub level: u8,
    pub hp: u16,
    pub max_hp: u16,
    pub mp: u16,
    pub max_mp: u16,
    pub base: Attributes,
    pub current: Attributes,
    pub resistances: [u8; RESISTANCE_COUNT],
    pub traits: Traits,
    pub weapon: u8,
    pub skills: SkillList,
    pub learned: Option<u8>,
    pub last_skill: Option<u8>,
    pub scripted: Scripted,
    pub effects: EffectSet,
    pub stages: StageSet,
    pub tension: u8,
    pub marks: Marks,
}

impl Default for Fighter {
    fn default() -> Self {
        Self {
            standing: Standing::Absent,
            ..Self::new(&FighterSpec::default())
        }
    }
}

impl Fighter {
    pub fn new(spec: &FighterSpec) -> Self {
        let base = Attributes {
            attack: spec.attack,
            defense: spec.defense,
            agility: spec.agility,
            wisdom: spec.wisdom,
        };
        Self {
            standing: Standing::Up,
            species_id: spec.species_id,
            family: spec.family,
            level: spec.level,
            hp: spec.max_hp,
            max_hp: spec.max_hp,
            mp: spec.max_mp,
            max_mp: spec.max_mp,
            base,
            current: base,
            resistances: spec.resistances,
            traits: spec.traits,
            weapon: spec.weapon,
            skills: spec.skills,
            learned: None,
            last_skill: None,
            scripted: Scripted::default(),
            effects: EffectSet::EMPTY,
            stages: StageSet::default(),
            tension: 0,
            marks: Marks::default(),
        }
    }

    pub const fn is_up(&self) -> bool {
        matches!(self.standing, Standing::Up)
    }

    pub const fn is_down(&self) -> bool {
        matches!(self.standing, Standing::Down)
    }

    pub const fn is_fallen(&self) -> bool {
        self.is_down() && self.hp == 0
    }

    pub const fn has(&self, effect: Effect) -> bool {
        self.effects.has(effect)
    }

    pub const fn is_dazed(&self) -> bool {
        self.has(Effect::Sleep) || self.has(Effect::Paralysis) || self.has(Effect::Confusion)
    }

    pub fn resistance(&self, element: u8) -> u8 {
        self.resistances
            .get(usize::from(element))
            .copied()
            .unwrap_or(0)
    }

    pub fn resists(&self, element: u8) -> bool {
        self.resistance(element) >= RESISTANT_TIER
    }

    pub fn breath_tiers(&self) -> [i32; 2] {
        BREATH_ELEMENTS.map(|element| i32::from(self.resistance(element)))
    }

    pub fn missing_hp(&self) -> i32 {
        i32::from(self.max_hp) - i32::from(self.hp)
    }

    pub fn missing_mp(&self) -> i32 {
        i32::from(self.max_mp) - i32::from(self.mp)
    }

    pub fn learned_skill(&self) -> Option<u8> {
        self.learned
            .filter(|_| self.skills.as_slice().len() < MAX_KNOWN_SKILLS)
    }

    pub fn known_skills(&self) -> impl Iterator<Item = u8> + '_ {
        let learned = self.learned_skill();
        self.skills.as_slice().iter().copied().chain(learned)
    }

    pub fn knows(&self, skill_id: u8) -> bool {
        self.skills.contains(skill_id) || self.learned_skill() == Some(skill_id)
    }

    pub fn refresh(&mut self, stat: StatKind) {
        let level = self.stages.get(stat).level;
        match stat {
            StatKind::Attack => {}
            StatKind::Defense => {
                self.current.defense = staged_stat(self.base.defense, level).max(1);
            }
            StatKind::Agility => self.current.agility = staged_stat(self.base.agility, level),
            StatKind::Wisdom => self.current.wisdom = staged_stat(self.base.wisdom, level),
        }
    }

    pub fn clear_stage(&mut self, stat: StatKind) {
        self.stages.set(stat, 0, 0);
        match stat {
            StatKind::Attack => {}
            StatKind::Defense => self.current.defense = self.base.defense,
            StatKind::Agility => self.current.agility = self.base.agility,
            StatKind::Wisdom => self.current.wisdom = self.base.wisdom,
        }
    }

    pub fn reset_condition(&mut self) {
        self.effects = EffectSet::EMPTY;
        for &stat in StatKind::ALL {
            self.clear_stage(stat);
        }
        self.drop_tension();
        self.marks
            .clear(Marks::CRITICAL | Marks::WARD_HIT | Marks::REVIVAL_GRANTED);
    }

    pub fn drop_tension(&mut self) {
        self.tension = 0;
        self.marks.clear(Marks::TENSION_SPENT);
    }

    pub fn hash_into(&self, hasher: &mut Fnv1a64) {
        hasher.write(&[
            self.standing as u8,
            self.family,
            self.level,
            self.weapon,
            self.tension,
            self.marks.0,
            u8::from(self.learned.is_some()),
            self.learned.unwrap_or(0),
            u8::from(self.last_skill.is_some()),
            self.last_skill.unwrap_or(0),
        ]);
        hasher.write_halves(&[
            self.species_id,
            self.hp,
            self.max_hp,
            self.mp,
            self.max_mp,
            self.base.attack,
            self.base.defense,
            self.base.agility,
            self.base.wisdom,
            self.current.defense,
            self.current.agility,
            self.current.wisdom,
        ]);
        self.scripted.hash_into(hasher);
        hasher.write(&self.resistances);
        hasher.write(&self.traits.bits().to_le_bytes());
        hasher.write(&self.skills.as_slice().len().to_le_bytes()[..1]);
        hasher.write(self.skills.as_slice());
        hasher.write(self.effects.as_bytes());
        for stage in self.stages.stages() {
            hasher.write(&[stage.level.to_le_bytes()[0], stage.turns]);
        }
    }
}

fn staged_stat(base: u16, level: i8) -> u16 {
    let staged = match level {
        -2 => base >> 2,
        -1 => base >> 1,
        1 => base.saturating_add(base >> 1),
        2 => base.saturating_mul(2),
        _ => base,
    };
    staged.min(MAX_ATTRIBUTE)
}
