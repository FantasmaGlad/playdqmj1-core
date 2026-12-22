use crate::spec::Traits;
use crate::state::RESISTANCE_COUNT;

const FIRST_BONUS: u8 = 128;
const FIRST_RESISTANCE: u8 = 188;
const LAST_RESISTANCE: u8 = 215;
const STEPS_PER_STAT: u8 = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TierEffect {
    None,
    Trait(u32),
    Bonus { stat: usize, step: usize },
    Resistance { element: usize },
}

impl TierEffect {
    pub fn from_code(code: u8) -> Option<Self> {
        match code {
            0 => Some(Self::None),
            1..=Traits::COUNT => Some(Self::Trait(Traits::bit(code))),
            FIRST_BONUS..FIRST_RESISTANCE => {
                let rank = code - FIRST_BONUS;
                Some(Self::Bonus {
                    stat: usize::from(rank / STEPS_PER_STAT),
                    step: usize::from((rank + 1) % STEPS_PER_STAT),
                })
            }
            FIRST_RESISTANCE..=LAST_RESISTANCE => {
                let element = usize::from(code - FIRST_RESISTANCE) + 1;
                (element < RESISTANCE_COUNT).then_some(Self::Resistance { element })
            }
            _ => None,
        }
    }
}
