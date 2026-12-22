use crate::rules::{SKILL_ATTACK, SKILL_DEFEND, SKILL_PSYCHE_UP};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionKind {
    Attack,
    Defend,
    PsycheUp,
    Skill(u8),
    Item(u8),
}

impl ActionKind {
    pub const fn from_skill(id: u8) -> Self {
        match id {
            SKILL_ATTACK => Self::Attack,
            SKILL_DEFEND => Self::Defend,
            SKILL_PSYCHE_UP => Self::PsycheUp,
            other => Self::Skill(other),
        }
    }

    pub(crate) const fn is_canonical(self) -> bool {
        match self {
            Self::Skill(id) => matches!(Self::from_skill(id), Self::Skill(_)),
            _ => true,
        }
    }

    pub(crate) const fn skill_id(self) -> Option<u8> {
        match self {
            Self::Attack => Some(SKILL_ATTACK),
            Self::Defend => Some(SKILL_DEFEND),
            Self::PsycheUp => Some(SKILL_PSYCHE_UP),
            Self::Skill(id) => Some(id),
            Self::Item(_) => None,
        }
    }
}
