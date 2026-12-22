use crate::coded::coded_enum;
use crate::error::SimError;
use crate::state::StatKind;

pub const EFFECT_COUNT: usize = 27;
pub const MAX_EFFECT_TURNS: u8 = 15;
pub const STAGE_LIMIT: i8 = 2;
pub const STAT_COUNT: usize = 4;

coded_enum! {
    Effect {
        Poison,
        Sleep,
        Paralysis,
        Confusion,
        Blindness,
        SpellSeal,
        DanceSeal,
        BreathSeal,
        WeakenedResistance,
        Stun,
        Pinned,
        Guard,
        SpellMirror,
        Shroud,
        BreathBarrier,
        FortifiedResistance,
        PhysicalCounter,
        Bulwark,
        Dodge,
        DeepBreath,
        ActionWard,
        CriticalWard,
        Regeneration,
        Exposed,
        PreparedRevival,
        PreparedHealing,
        Memorizing,
    }
}

impl Effect {
    pub const fn max_level(self) -> u8 {
        match self {
            Self::Blindness | Self::Stun | Self::PreparedHealing => 3,
            Self::Poison | Self::WeakenedResistance | Self::BreathBarrier => 2,
            _ => 1,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActiveEffect {
    pub effect: Effect,
    pub level: u8,
    pub turns: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EffectSet([u8; EFFECT_COUNT]);

impl Default for EffectSet {
    fn default() -> Self {
        Self::EMPTY
    }
}

impl EffectSet {
    pub const EMPTY: Self = Self([0; EFFECT_COUNT]);

    pub fn from_bytes(bytes: [u8; EFFECT_COUNT]) -> Result<Self, SimError> {
        let valid = Effect::ALL.iter().zip(bytes).all(|(effect, packed)| {
            let level = packed >> 4;
            level <= effect.max_level() && (level > 0 || packed == 0)
        });
        if valid {
            Ok(Self(bytes))
        } else {
            Err(SimError::InvalidEffects)
        }
    }

    pub const fn as_bytes(&self) -> &[u8; EFFECT_COUNT] {
        &self.0
    }

    pub const fn level(&self, effect: Effect) -> u8 {
        self.0[effect as usize] >> 4
    }

    pub const fn turns(&self, effect: Effect) -> u8 {
        self.0[effect as usize] & MAX_EFFECT_TURNS
    }

    pub const fn has(&self, effect: Effect) -> bool {
        self.level(effect) > 0
    }

    pub fn set(&mut self, effect: Effect, level: u8, turns: u8) {
        let level = level.clamp(1, effect.max_level());
        self.0[usize::from(effect.as_u8())] = (level << 4) | turns.min(MAX_EFFECT_TURNS);
    }

    #[must_use]
    pub fn without_turns(&self) -> Self {
        Self(self.0.map(|packed| packed & !MAX_EFFECT_TURNS))
    }

    pub fn clear(&mut self, effect: Effect) -> bool {
        core::mem::take(&mut self.0[usize::from(effect.as_u8())]) != 0
    }

    pub fn iter(&self) -> impl Iterator<Item = ActiveEffect> + '_ {
        Effect::ALL
            .iter()
            .filter(|effect| self.has(**effect))
            .map(|&effect| ActiveEffect {
                effect,
                level: self.level(effect),
                turns: self.turns(effect),
            })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Stage {
    pub level: i8,
    pub turns: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct StageSet([Stage; STAT_COUNT]);

impl StageSet {
    pub fn from_stages(stages: [Stage; STAT_COUNT]) -> Result<Self, SimError> {
        let valid = stages.iter().all(|stage| {
            stage.level.abs() <= STAGE_LIMIT
                && stage.turns <= MAX_EFFECT_TURNS
                && (stage.level != 0 || stage.turns == 0)
        });
        if valid {
            Ok(Self(stages))
        } else {
            Err(SimError::InvalidStages)
        }
    }

    pub const fn stages(&self) -> &[Stage; STAT_COUNT] {
        &self.0
    }

    pub const fn get(&self, stat: StatKind) -> Stage {
        self.0[stat as usize]
    }

    pub fn set(&mut self, stat: StatKind, level: i8, turns: u8) {
        let level = level.clamp(-STAGE_LIMIT, STAGE_LIMIT);
        let turns = if level == 0 {
            0
        } else {
            turns.min(MAX_EFFECT_TURNS)
        };
        self.0[usize::from(stat.as_u8())] = Stage { level, turns };
    }

    #[must_use]
    pub fn without_turns(&self) -> Self {
        Self(self.0.map(|stage| Stage { turns: 0, ..stage }))
    }
}
