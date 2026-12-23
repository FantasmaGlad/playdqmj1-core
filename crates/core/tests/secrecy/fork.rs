use playdqmj1_core::sim::{BattleOrder, ChangeSource, LogEvent, MissCause};

use crate::duel::Shown;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Cause {
    OneFalls,
    OneRecoversHp,
    OneRecoversMp,
    OneLosesFewerMp,
    AimFollowsVitals,
    DiceFollowAim,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Vitals {
    pub hp: u16,
    pub max_hp: u16,
    pub mp: u16,
    pub max_mp: u16,
}

struct Branch<'t> {
    event: Option<LogEvent>,
    earlier: &'t [LogEvent],
    vitals: [Vitals; 8],
    orders: &'t [BattleOrder],
    draws: u32,
}

impl<'t> Branch<'t> {
    fn at(turn: &'t Shown, shown: usize) -> Self {
        let line = turn.screen.get(shown);
        let raw = line.map_or(turn.log.len(), |line| line.raw);
        let mut vitals = turn.vitals;
        let earlier = &turn.log[..raw];
        for event in earlier {
            apply(&mut vitals, *event);
        }
        Self {
            event: turn.log.get(raw).copied(),
            earlier,
            vitals,
            orders: &turn.orders,
            draws: turn.draws,
        }
    }

    fn of(&self, slot: u8) -> Vitals {
        self.vitals[usize::from(slot)]
    }

    fn must_aim_again(&self, actor: u8) -> bool {
        self.orders
            .iter()
            .any(|order| order.actor == actor && self.of(order.target).hp == 0)
    }

    fn has_aimed_again(&self) -> bool {
        self.earlier.iter().any(|event| match *event {
            LogEvent::ActionStarted { actor, target, .. } => self
                .orders
                .iter()
                .any(|order| order.actor == actor && order.target != target),
            _ => false,
        })
    }
}

fn apply(vitals: &mut [Vitals; 8], event: LogEvent) {
    match event {
        LogEvent::Damaged { target, amount, .. } => {
            let one = &mut vitals[usize::from(target)];
            one.hp = one.hp.saturating_sub(amount);
        }
        LogEvent::Healed { target, amount, .. } => {
            let one = &mut vitals[usize::from(target)];
            one.hp = (one.hp + amount).min(one.max_hp);
        }
        LogEvent::MpChanged { target, delta, .. } => {
            let one = &mut vitals[usize::from(target)];
            one.mp = one.mp.saturating_add_signed(delta).min(one.max_mp);
        }
        _ => {}
    }
}

impl Cause {
    pub const ALL: [Self; 6] = [
        Self::OneFalls,
        Self::OneRecoversHp,
        Self::OneRecoversMp,
        Self::OneLosesFewerMp,
        Self::AimFollowsVitals,
        Self::DiceFollowAim,
    ];
}

type Rule = fn(&Branch, &Branch) -> bool;

const RULES: [(Cause, Rule); 6] = [
    (Cause::OneFalls, one_falls),
    (Cause::OneRecoversHp, one_recovers_hp),
    (Cause::OneRecoversMp, one_recovers_mp),
    (Cause::OneLosesFewerMp, one_loses_fewer_mp),
    (Cause::AimFollowsVitals, aim_follows_vitals),
    (Cause::DiceFollowAim, dice_follow_aim),
];

fn one_falls(one: &Branch, other: &Branch) -> bool {
    matches!(one.event, Some(LogEvent::Fainted { target })
        if one.of(target).hp == 0 && other.of(target).hp > 0)
}

fn one_recovers_hp(one: &Branch, other: &Branch) -> bool {
    let Some(LogEvent::Healed { target, source, .. }) = one.event else {
        return false;
    };
    let passed_over = match other.event {
        Some(LogEvent::Healed {
            target: next,
            source: same,
            ..
        }) => next != target && same == source,
        _ => {
            matches!(source, ChangeSource::Trait | ChangeSource::Regeneration)
                || is_missed(other.event, target)
        }
    };
    let (wounded, whole) = (one.of(target), other.of(target));
    wounded.hp < wounded.max_hp && whole.hp == whole.max_hp && passed_over
}

fn one_recovers_mp(one: &Branch, other: &Branch) -> bool {
    let Some(LogEvent::MpChanged {
        target, delta: 1.., ..
    }) = one.event
    else {
        return false;
    };
    let (thirsty, full) = (one.of(target), other.of(target));
    thirsty.mp < thirsty.max_mp && full.mp == full.max_mp && is_missed(other.event, target)
}

fn one_loses_fewer_mp(one: &Branch, other: &Branch) -> bool {
    let Some(LogEvent::MpChanged {
        target,
        delta: delta @ ..0,
        source: ChangeSource::Action | ChangeSource::Reflection,
    }) = one.event
    else {
        return false;
    };
    let left = other.of(target).mp;
    match other.event {
        Some(LogEvent::MpChanged {
            target: same,
            delta: fewer,
            ..
        }) => same == target && fewer > delta && fewer.unsigned_abs() == left,
        event => left == 0 && is_missed(event, target),
    }
}

fn aim_follows_vitals(one: &Branch, other: &Branch) -> bool {
    match (one.event, other.event) {
        (
            Some(LogEvent::ActionStarted {
                actor,
                target,
                kind,
            }),
            Some(LogEvent::ActionStarted {
                actor: same,
                target: aimed,
                kind: alike,
            }),
        ) => same == actor && alike == kind && aimed != target && one.must_aim_again(actor),
        _ => false,
    }
}

fn dice_follow_aim(one: &Branch, other: &Branch) -> bool {
    let struck = blow_target(one.event);
    struck.is_some()
        && struck == blow_target(other.event)
        && one.draws != other.draws
        && one.has_aimed_again()
}

const fn blow_target(event: Option<LogEvent>) -> Option<u8> {
    match event {
        Some(
            LogEvent::Damaged {
                target,
                source: ChangeSource::Action,
                ..
            }
            | LogEvent::Missed {
                target,
                cause: MissCause::Evaded,
            },
        ) => Some(target),
        _ => None,
    }
}

const fn is_missed(event: Option<LogEvent>, slot: u8) -> bool {
    matches!(
        event,
        Some(LogEvent::Missed {
            target,
            cause: MissCause::NoEffect | MissCause::Failed,
        }) if target == slot
    )
}

pub fn first_unlike_line(plain: &Shown, veiled: &Shown) -> Option<usize> {
    let lines = plain.screen.len().max(veiled.screen.len());
    (0..lines).find(|&at| plain.line(at) != veiled.line(at))
}

pub fn explain_fork(plain: &Shown, veiled: &Shown, at: usize) -> Result<Cause, String> {
    let (one, other) = (Branch::at(plain, at), Branch::at(veiled, at));
    RULES
        .iter()
        .find(|(_, rule)| rule(&one, &other) || rule(&other, &one))
        .map(|&(cause, _)| cause)
        .ok_or_else(|| format!("{:?} against {:?}", one.event, other.event))
}
