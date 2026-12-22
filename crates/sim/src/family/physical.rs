use crate::amount::{capped, percent, saturate_i16};
use crate::deed::{Deed, HitKind};
use crate::effects::Effect;
use crate::engine::{Engine, Step};
use crate::error::SimError;
use crate::family::Flow;
use crate::family::rider::Rider;
use crate::report::ChangeSource;
use crate::state::side_of;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Aftermath {
    Nothing,
    Recoil,
    Exposure,
    EchoedAmount,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Blow {
    share: (i32, i32),
    pub hunted_family: Option<u8>,
    pub rider: Option<Rider>,
    pub aftermath: Aftermath,
}

impl Blow {
    const PLAIN: Self = Self::scaled(1, 1);

    const fn scaled(numerator: i32, denominator: i32) -> Self {
        Self {
            share: (numerator, denominator),
            hunted_family: None,
            rider: None,
            aftermath: Aftermath::Nothing,
        }
    }

    pub fn from_formula(formula: u8) -> Option<Self> {
        Some(match formula {
            0 | 94 => Self::PLAIN,
            80 => Self {
                aftermath: Aftermath::EchoedAmount,
                ..Self::scaled(11, 10)
            },
            81..=93 if formula % 2 == 1 => Self::scaled(13, 10),
            82..=92 => Self::scaled(11, 10),
            95 => Self {
                hunted_family: Some(2),
                ..Self::scaled(3, 2)
            },
            96 => Self {
                hunted_family: Some(8),
                ..Self::scaled(2, 1)
            },
            103 => Self {
                aftermath: Aftermath::Recoil,
                ..Self::scaled(2, 1)
            },
            106 => Self {
                rider: Some(Rider::StealItem),
                ..Self::scaled(1, 10)
            },
            144 => Self {
                aftermath: Aftermath::Exposure,
                ..Self::scaled(2, 1)
            },
            174 => Self::scaled(80, 100),
            100 | 104 | 105 | 107..=117 => Self {
                rider: Rider::from_formula(formula),
                ..Self::PLAIN
            },
            _ => return None,
        })
    }

    pub fn estimated(self, amount: i32, family: u8) -> i32 {
        match (self.hunted_family, self.share) {
            (Some(hunted), _) if hunted == family => amount + (amount >> 1),
            (None, (numerator, 10)) if numerator > 10 => amount * numerator / 10,
            _ => amount,
        }
    }

    const fn applies_to(self, family: u8) -> bool {
        match self.hunted_family {
            Some(hunted) => hunted == family,
            None => true,
        }
    }
}

fn sweep_share(amount: i32, rank: usize, second: i32) -> i32 {
    match rank {
        1 => percent(amount, 75) + i32::from(amount * second % 100 != 0),
        2 => percent(amount, 50) + i32::from(amount * 50 % 100 != 0),
        _ => amount,
    }
}

impl Engine<'_, '_> {
    pub fn plain_strike(&mut self, deed: &mut Deed, target: u8) -> Step {
        let armed = deed.source != ChangeSource::Riposte;
        let amount = self.physical_blow(deed, target, armed)?;
        if deed.seen(target).kind == HitKind::Death {
            deed.hit(target).amount = saturate_i16(amount);
            return Ok(());
        }
        self.strike_hit(deed, target, amount);
        Ok(())
    }

    pub fn strike(&mut self, deed: &mut Deed, blow: Blow) -> Result<Flow, SimError> {
        let target = deed.target;
        self.plain_strike(deed, target)?;
        if blow.applies_to(self.fighter(target).family) {
            scale(deed, target, blow.share);
        }
        if blow.aftermath == Aftermath::Exposure {
            self.gain(deed.actor, Effect::Exposed, 1, 0)?;
        }
        Ok(Flow::Resolve)
    }

    pub fn sweep(&mut self, deed: &mut Deed) -> Result<Flow, SimError> {
        let struck = self.standing_members(side_of(deed.target));
        for (rank, slot) in struck.iter().enumerate() {
            self.plain_strike(deed, slot)?;
            let hit = deed.hit(slot);
            hit.amount = saturate_i16(sweep_share(i32::from(hit.amount), rank, 70));
        }
        Ok(Flow::Resolve)
    }

    pub fn answer_blow(&mut self, deed: &mut Deed, striker: u8) {
        let raw = self.physical_roll(striker, deed.target);
        let amount = self.answered_amount(deed, striker, raw);
        self.answer_with(deed, striker, amount);
    }

    pub fn answered_amount(&self, deed: &Deed, raiser: u8, raw: i32) -> i32 {
        let skill = &deed.skill;
        let boosted = self.adept_bonus(raiser, skill, raw);
        let side = side_of(deed.actor);
        let amount = self.tension_bonus(raiser, deed.target, skill, side, boosted);
        capped(amount, skill.cap)
    }

    pub fn answer_with(&self, deed: &mut Deed, slot: u8, amount: i32) {
        let resisted = self.resisted_answer(deed.target, &deed.skill, amount);
        let hit = deed.hit(slot);
        hit.landed = false;
        hit.kind = HitKind::Damage;
        hit.amount = saturate_i16(resisted);
        hit.land();
    }

    pub fn mirror_strike(&mut self, deed: &mut Deed, blow: Blow) -> Step {
        let actor = deed.actor;
        if blow.aftermath == Aftermath::EchoedAmount {
            let target = deed.target;
            self.plain_strike(deed, target)?;
            let hit = deed.hit(actor);
            hit.amount = saturate_i16(i32::from(hit.amount) * blow.share.0 / blow.share.1);
            return Ok(());
        }
        self.answer_blow(deed, actor);
        if blow.applies_to(self.fighter(deed.target).family) {
            scale(deed, actor, blow.share);
        }
        if blow.aftermath == Aftermath::Exposure {
            self.gain(actor, Effect::Exposed, 1, 0)?;
        }
        Ok(())
    }

    pub fn mirror_sweep(&mut self, deed: &mut Deed) {
        for (rank, slot) in self
            .standing_members(side_of(deed.actor))
            .iter()
            .enumerate()
        {
            self.answer_blow(deed, slot);
            let hit = deed.hit(slot);
            hit.amount = saturate_i16(sweep_share(i32::from(hit.amount), rank, 75));
        }
    }
}

fn scale(deed: &mut Deed, slot: u8, (numerator, denominator): (i32, i32)) {
    let hit = deed.hit(slot);
    hit.amount = saturate_i16(i32::from(hit.amount) * numerator / denominator);
    if hit.kind != HitKind::Death {
        hit.landed = hit.amount != 0;
    }
}
