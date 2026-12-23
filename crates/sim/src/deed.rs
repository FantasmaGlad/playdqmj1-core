use crate::report::ChangeSource;
use crate::skill::{Scope, Skill};
use crate::state::MAX_SLOTS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum HitKind {
    #[default]
    None,
    Damage,
    Heal,
    Death,
    Revive,
    Absorb,
    Change,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Hit {
    pub landed: bool,
    pub turned: bool,
    pub kind: HitKind,
    pub amount: i16,
}

impl Hit {
    pub fn land(&mut self) {
        if self.kind != HitKind::Death && self.amount != 0 {
            self.landed = true;
        }
    }

    pub const fn doom(&mut self) {
        self.kind = HitKind::Death;
        self.landed = true;
    }

    pub fn cancel(&mut self) {
        self.amount = 0;
        self.landed = false;
    }

    pub fn refuse(&mut self) {
        self.kind = HitKind::None;
        self.landed = false;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Deflector {
    #[default]
    None,
    Mirror,
    Headwind,
    Interceptor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Deed {
    pub actor: u8,
    pub target: u8,
    pub skill: Skill,
    pub hits: [Hit; MAX_SLOTS],
    pub walking: bool,
    pub next: Option<u8>,
    pub spent_mp: i16,
    pub reflecting: bool,
    pub missed: bool,
    pub deflector: Deflector,
    pub source: ChangeSource,
}

impl Deed {
    pub const fn new(actor: u8, target: u8, skill: Skill) -> Self {
        Self {
            actor,
            target,
            skill,
            hits: [Hit {
                landed: false,
                turned: false,
                kind: HitKind::None,
                amount: 0,
            }; MAX_SLOTS],
            walking: false,
            next: None,
            spent_mp: 0,
            reflecting: false,
            missed: false,
            deflector: Deflector::None,
            source: ChangeSource::Action,
        }
    }

    pub const fn hit(&mut self, slot: u8) -> &mut Hit {
        &mut self.hits[slot as usize % MAX_SLOTS]
    }

    pub const fn seen(&self, slot: u8) -> Hit {
        self.hits[slot as usize % MAX_SLOTS]
    }

    pub fn is_last(&self) -> bool {
        !self.walking || self.next.is_none()
    }

    pub fn strikes_group(&self) -> bool {
        self.skill.spread && !self.walking
    }

    pub fn is_side_wide(&self) -> bool {
        self.skill.scope == Scope::Side
    }
}
