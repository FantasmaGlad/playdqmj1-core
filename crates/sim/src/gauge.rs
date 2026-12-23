use crate::fighter::Fighter;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Gauge {
    Hp,
    MaxHp,
    Mp,
    Attack,
    Defense,
    Agility,
    Wisdom,
}

impl Gauge {
    pub fn of(self, fighter: &Fighter) -> i32 {
        i32::from(match self {
            Self::Hp => fighter.hp,
            Self::MaxHp => fighter.max_hp,
            Self::Mp => fighter.mp,
            Self::Attack => fighter.current.attack,
            Self::Defense => fighter.current.defense,
            Self::Agility => fighter.current.agility,
            Self::Wisdom => fighter.current.wisdom,
        })
    }
}
