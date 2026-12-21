use playdqmj1_sim::{
    ActionOutcome, BattleEvent, EventBuffer, MAX_SLOTS, MAX_TURN_EVENTS, StatKind, TurnSummary,
};

use crate::codec::{Reader, Writer};
use crate::error::ProtoError;

pub fn write_turn_summary(w: &mut Writer<'_>, summary: &TurnSummary) -> Result<(), ProtoError> {
    if summary.events_written > MAX_TURN_EVENTS {
        return Err(ProtoError::InvalidEventCount {
            count: u8::try_from(summary.events_written).unwrap_or(u8::MAX),
            max: MAX_TURN_EVENTS,
        });
    }
    w.write_u16(summary.turn)?;
    w.write_u64(summary.pre_digest)?;
    w.write_u64(summary.post_digest)?;
    w.write_u32(summary.prng_draws)?;
    let count =
        u8::try_from(summary.events_written).map_err(|_| ProtoError::InvalidEventCount {
            count: u8::MAX,
            max: MAX_TURN_EVENTS,
        })?;
    w.write_u8(count)
}

pub fn read_turn_summary(r: &mut Reader<'_>) -> Result<TurnSummary, ProtoError> {
    let turn = r.read_u16()?;
    let pre_digest = r.read_u64()?;
    let post_digest = r.read_u64()?;
    let prng_draws = r.read_u32()?;
    let events_written = r.read_u8()?;
    if usize::from(events_written) > MAX_TURN_EVENTS {
        return Err(ProtoError::InvalidEventCount {
            count: events_written,
            max: MAX_TURN_EVENTS,
        });
    }
    Ok(TurnSummary {
        turn,
        pre_digest,
        post_digest,
        prng_draws,
        events_written: usize::from(events_written),
    })
}

pub fn write_events(w: &mut Writer<'_>, events: &EventBuffer) -> Result<(), ProtoError> {
    let slice = events.as_slice();
    let count = u8::try_from(slice.len()).map_err(|_| ProtoError::InvalidEventCount {
        count: u8::MAX,
        max: MAX_TURN_EVENTS,
    })?;
    w.write_u8(count)?;
    for event in slice {
        write_battle_event(w, event)?;
    }
    Ok(())
}

pub fn read_events(r: &mut Reader<'_>) -> Result<EventBuffer, ProtoError> {
    let count = r.read_u8()?;
    if usize::from(count) > MAX_TURN_EVENTS {
        return Err(ProtoError::InvalidEventCount {
            count,
            max: MAX_TURN_EVENTS,
        });
    }
    let mut buffer = EventBuffer::new();
    for _ in 0..count {
        let ev = read_battle_event(r)?;
        buffer.push(ev).map_err(|_| ProtoError::InvalidEventCount {
            count,
            max: MAX_TURN_EVENTS,
        })?;
    }
    Ok(buffer)
}

fn write_battle_event(w: &mut Writer<'_>, ev: &BattleEvent) -> Result<(), ProtoError> {
    if usize::from(ev.actor) >= MAX_SLOTS {
        return Err(ProtoError::InvalidSlot(ev.actor));
    }
    if usize::from(ev.target) >= MAX_SLOTS {
        return Err(ProtoError::InvalidSlot(ev.target));
    }
    w.write_u8(ev.actor)?;
    w.write_u8(ev.target)?;
    w.write_u8(ev.tokugi_id)?;
    w.write_u16(ev.target_hp_after)?;
    write_outcome(w, ev.outcome)
}

fn read_battle_event(r: &mut Reader<'_>) -> Result<BattleEvent, ProtoError> {
    let actor = r.read_u8()?;
    let target = r.read_u8()?;
    if usize::from(actor) >= MAX_SLOTS {
        return Err(ProtoError::InvalidSlot(actor));
    }
    if usize::from(target) >= MAX_SLOTS {
        return Err(ProtoError::InvalidSlot(target));
    }
    let tokugi_id = r.read_u8()?;
    let target_hp_after = r.read_u16()?;
    let outcome = read_outcome(r)?;
    Ok(BattleEvent {
        actor,
        target,
        tokugi_id,
        outcome,
        target_hp_after,
    })
}

fn write_outcome(w: &mut Writer<'_>, outcome: ActionOutcome) -> Result<(), ProtoError> {
    match outcome {
        ActionOutcome::HitDamage { amount } => write_u16_outcome(w, 0, amount),
        ActionOutcome::CriticalDamage { amount } => write_u16_outcome(w, 1, amount),
        ActionOutcome::Absorbed { amount } => write_u16_outcome(w, 2, amount),
        ActionOutcome::Bounced { amount } => write_u16_outcome(w, 3, amount),
        ActionOutcome::Immune => w.write_u8(4),
        ActionOutcome::Guarded => w.write_u8(5),
        ActionOutcome::TensionUp { stage } => {
            w.write_u8(6)?;
            w.write_u8(stage)
        }
        ActionOutcome::Healed { amount } => write_u16_outcome(w, 7, amount),
        ActionOutcome::CuredStatus => w.write_u8(8),
        ActionOutcome::StatChanged { stat, stage } => {
            w.write_u8(9)?;
            w.write_u8(stat_to_u8(stat))?;
            w.write_i8(stage)
        }
        ActionOutcome::Evaded => w.write_u8(10),
        ActionOutcome::StatusBlocked => w.write_u8(11),
        ActionOutcome::PoisonTick { amount } => write_u16_outcome(w, 12, amount),
        ActionOutcome::ScoutAttempt {
            percent_bp,
            succeeded,
        } => {
            w.write_u8(13)?;
            w.write_u16(percent_bp)?;
            w.write_bool(succeeded)
        }
        ActionOutcome::SkippedDead => w.write_u8(14),
    }
}

fn read_outcome(r: &mut Reader<'_>) -> Result<ActionOutcome, ProtoError> {
    match r.read_u8()? {
        0 => Ok(ActionOutcome::HitDamage {
            amount: r.read_u16()?,
        }),
        1 => Ok(ActionOutcome::CriticalDamage {
            amount: r.read_u16()?,
        }),
        2 => Ok(ActionOutcome::Absorbed {
            amount: r.read_u16()?,
        }),
        3 => Ok(ActionOutcome::Bounced {
            amount: r.read_u16()?,
        }),
        4 => Ok(ActionOutcome::Immune),
        5 => Ok(ActionOutcome::Guarded),
        6 => Ok(ActionOutcome::TensionUp {
            stage: r.read_u8()?,
        }),
        7 => Ok(ActionOutcome::Healed {
            amount: r.read_u16()?,
        }),
        8 => Ok(ActionOutcome::CuredStatus),
        9 => Ok(ActionOutcome::StatChanged {
            stat: stat_from_u8(r.read_u8()?)?,
            stage: r.read_i8()?,
        }),
        10 => Ok(ActionOutcome::Evaded),
        11 => Ok(ActionOutcome::StatusBlocked),
        12 => Ok(ActionOutcome::PoisonTick {
            amount: r.read_u16()?,
        }),
        13 => Ok(ActionOutcome::ScoutAttempt {
            percent_bp: r.read_u16()?,
            succeeded: r.read_bool()?,
        }),
        14 => Ok(ActionOutcome::SkippedDead),
        tag => Err(ProtoError::InvalidOutcomeTag(tag)),
    }
}

fn write_u16_outcome(w: &mut Writer<'_>, tag: u8, amount: u16) -> Result<(), ProtoError> {
    w.write_u8(tag)?;
    w.write_u16(amount)
}

const fn stat_to_u8(stat: StatKind) -> u8 {
    match stat {
        StatKind::Attack => 0,
        StatKind::Defense => 1,
        StatKind::Agility => 2,
        StatKind::Wisdom => 3,
    }
}

const fn stat_from_u8(raw: u8) -> Result<StatKind, ProtoError> {
    match raw {
        0 => Ok(StatKind::Attack),
        1 => Ok(StatKind::Defense),
        2 => Ok(StatKind::Agility),
        3 => Ok(StatKind::Wisdom),
        _ => Err(ProtoError::InvalidStatKind(raw)),
    }
}
