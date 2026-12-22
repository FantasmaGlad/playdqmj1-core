use crate::deed::Deed;
use crate::effects::Effect;
use crate::engine::{Engine, Step};
use crate::family::Flow;
use crate::report::LossCause;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Cure {
    Venom,
    Numbness,
    Paralysis,
    Everything,
}

impl Cure {
    pub const fn from_formula(formula: u8) -> Self {
        match formula {
            39 => Self::Venom,
            _ => Self::Numbness,
        }
    }

    pub const fn effects(self) -> &'static [Effect] {
        match self {
            Self::Venom => &[Effect::Poison],
            Self::Numbness => &[Effect::Paralysis, Effect::Sleep],
            Self::Paralysis => &[Effect::Paralysis],
            Self::Everything => &[
                Effect::Poison,
                Effect::Paralysis,
                Effect::Sleep,
                Effect::Confusion,
            ],
        }
    }
}

impl Engine<'_, '_> {
    fn suffers(&self, target: u8, cure: Cure) -> bool {
        cure.effects()
            .iter()
            .any(|&effect| self.has(target, effect))
    }

    pub fn examine(&mut self, deed: &mut Deed, cure: Cure) -> Flow {
        let target = deed.target;
        deed.hit(target).landed = self.suffers(target, cure);
        Flow::Resolve
    }

    pub fn mirror_cure(&mut self, deed: &mut Deed, cure: Cure) {
        let actor = deed.actor;
        deed.hit(actor).landed = self.suffers(deed.target, cure);
    }

    pub fn apply_cure(&mut self, deed: &Deed, cure: Cure) -> Step {
        if deed.seen(deed.target).turned {
            return Ok(());
        }
        self.settle_cure(deed, cure, deed.target)
    }

    pub fn settle_cure(&mut self, deed: &Deed, cure: Cure, proof: u8) -> Step {
        let target = deed.target;
        if !deed.seen(proof).landed {
            return Ok(());
        }
        if self.fighter(target).is_dazed() && cure != Cure::Venom {
            self.end_turn_of(target);
        }
        self.lose_all(target, cure.effects(), LossCause::Cured)
    }
}
