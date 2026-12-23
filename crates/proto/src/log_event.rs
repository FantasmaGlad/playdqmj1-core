use playdqmj1_sim::{
    ChangeSource, Effect, LogEvent, LossCause, LostCause, MAX_TENSION, MissCause, Outline,
    SideEffect, StatKind,
};

use crate::codec::{Reader, Writer};
use crate::error::ProtoError;
use crate::orders::{read_action, write_action};
use crate::shown::ShownEvent;
use crate::sides::{check_item_slot, check_side, check_slot, winner_code, winner_from_code};

pub const MAX_CHANCE_BP: u16 = 10_000;

pub(crate) const MAX_EVENT_LEN: usize = 4;

const ACTION_STARTED: u8 = 0;
const ACTION_LOST: u8 = 1;
const DAMAGED: u8 = 2;
const MISSED: u8 = 3;
const HEALED: u8 = 4;
const MP_CHANGED: u8 = 5;
const REFLECTED: u8 = 6;
const EFFECT_GAINED: u8 = 7;
const EFFECT_LOST: u8 = 8;
const STAGE_CHANGED: u8 = 9;
const TENSION_CHANGED: u8 = 10;
const SIDE_EFFECT_CHANGED: u8 = 11;
const ITEM_USED: u8 = 12;
const SCOUT_ATTEMPTED: u8 = 13;
const FAINTED: u8 = 14;
const REVIVED: u8 = 15;
const LEFT: u8 = 16;
const TURN_ENDED: u8 = 17;
const BATTLE_ENDED: u8 = 18;
const HEALED_UNSAID: u8 = 19;
const MP_RESTORED_UNSAID: u8 = 20;
const ITEM_USED_UNSAID: u8 = 21;

const TAG_SHIFT: u8 = 3;
const SUBJECT_MASK: u8 = (1 << TAG_SHIFT) - 1;
const FLAG: u8 = 1 << 7;
const SCOUTED: u16 = 1 << 15;
const EFFECT_SHIFT: u8 = 5;
const EFFECT_MASK: u8 = (1 << EFFECT_SHIFT) - 1;
const STAT_SHIFT: u8 = 2;
const STAT_MASK: u8 = (1 << STAT_SHIFT) - 1;
const STAGES: [i8; 5] = [-2, -1, 0, 1, 2];

const fn flag(set: bool) -> u8 {
    if set { FLAG } else { 0 }
}

pub(crate) fn write_event(w: &mut Writer<'_>, event: ShownEvent) -> Result<(), ProtoError> {
    match event {
        ShownEvent::Told(event) => write_told(w, event),
        ShownEvent::Outlined(outline) => write_outline(w, outline),
    }
}

fn write_outline(w: &mut Writer<'_>, outline: Outline) -> Result<(), ProtoError> {
    let (tag, slot, code) = match outline {
        Outline::Healed { target, source } => (HEALED_UNSAID, check_slot(target)?, source.as_u8()),
        Outline::MpRestored { target, source } => {
            (MP_RESTORED_UNSAID, check_slot(target)?, source.as_u8())
        }
        Outline::ItemUsed { actor, item_id } => {
            (ITEM_USED_UNSAID, check_item_slot(actor)?, item_id)
        }
    };
    w.write_slice(&[(tag << TAG_SHIFT) | slot, code])
}

fn write_told(w: &mut Writer<'_>, event: LogEvent) -> Result<(), ProtoError> {
    let (tag, subject) = event_head(event)?;
    w.write_u8((tag << TAG_SHIFT) | subject)?;
    write_event_body(w, event)
}

fn event_head(event: LogEvent) -> Result<(u8, u8), ProtoError> {
    let (tag, slot) = match event {
        LogEvent::ActionStarted { actor, .. } => (ACTION_STARTED, actor),
        LogEvent::ActionLost { actor, .. } => (ACTION_LOST, actor),
        LogEvent::Damaged { target, .. } => (DAMAGED, target),
        LogEvent::Missed { target, .. } => (MISSED, target),
        LogEvent::Healed { target, .. } => (HEALED, target),
        LogEvent::MpChanged { target, .. } => (MP_CHANGED, target),
        LogEvent::Reflected { from, .. } => (REFLECTED, from),
        LogEvent::EffectGained { target, .. } => (EFFECT_GAINED, target),
        LogEvent::EffectLost { target, .. } => (EFFECT_LOST, target),
        LogEvent::StageChanged { target, .. } => (STAGE_CHANGED, target),
        LogEvent::TensionChanged { target, .. } => (TENSION_CHANGED, target),
        LogEvent::ItemUsed { actor, .. } => return Ok((ITEM_USED, check_item_slot(actor)?)),
        LogEvent::ScoutAttempted { target, .. } => (SCOUT_ATTEMPTED, target),
        LogEvent::Fainted { target } => (FAINTED, target),
        LogEvent::Revived { target } => (REVIVED, target),
        LogEvent::Left { target } => (LEFT, target),
        LogEvent::TurnEnded { .. } => (TURN_ENDED, 0),
        LogEvent::SideEffectChanged { side, .. } => {
            return Ok((SIDE_EFFECT_CHANGED, check_side(side)?));
        }
        LogEvent::BattleEnded { winner } => return Ok((BATTLE_ENDED, winner_code(winner)?)),
    };
    Ok((tag, check_slot(slot)?))
}

fn write_event_body(w: &mut Writer<'_>, event: LogEvent) -> Result<(), ProtoError> {
    match event {
        LogEvent::ActionStarted { target, kind, .. } => write_action(w, target, kind),
        LogEvent::ActionLost { cause, .. } => w.write_u8(cause.as_u8()),
        LogEvent::Missed { cause, .. } => w.write_u8(cause.as_u8()),
        LogEvent::Damaged {
            amount,
            source,
            critical,
            ..
        } => write_amount(w, amount.to_le_bytes(), source.as_u8() | flag(critical)),
        LogEvent::Healed { amount, source, .. } => {
            write_amount(w, amount.to_le_bytes(), source.as_u8())
        }
        LogEvent::MpChanged { delta, source, .. } => {
            write_amount(w, delta.to_le_bytes(), source.as_u8())
        }
        LogEvent::Reflected { onto, .. } => w.write_u8(check_slot(onto)?),
        LogEvent::EffectGained { effect, level, .. } => {
            w.write_u8(effect.as_u8() | (check_level(effect, level)? << EFFECT_SHIFT))
        }
        LogEvent::EffectLost { effect, cause, .. } => {
            w.write_u8(effect.as_u8() | (cause.as_u8() << EFFECT_SHIFT))
        }
        LogEvent::StageChanged { stat, level, .. } => w.write_u8(pack_stage_change(stat, level)?),
        LogEvent::TensionChanged { stage, .. } => w.write_u8(check_tension(stage)?),
        LogEvent::SideEffectChanged { effect, active, .. } => {
            w.write_u8(effect.as_u8() | flag(active))
        }
        LogEvent::ItemUsed {
            item_id, consumed, ..
        } => w.write_slice(&[item_id, u8::from(consumed)]),
        LogEvent::ScoutAttempted {
            chance_bp,
            succeeded,
            ..
        } => w.write_u16(check_chance(chance_bp)? | if succeeded { SCOUTED } else { 0 }),
        LogEvent::TurnEnded { turn } => w.write_u16(turn),
        LogEvent::Fainted { .. }
        | LogEvent::Revived { .. }
        | LogEvent::Left { .. }
        | LogEvent::BattleEnded { .. } => Ok(()),
    }
}

fn write_amount(w: &mut Writer<'_>, amount: [u8; 2], code: u8) -> Result<(), ProtoError> {
    w.write_slice(&amount)?;
    w.write_u8(code)
}

pub(crate) fn read_event(r: &mut Reader<'_>) -> Result<ShownEvent, ProtoError> {
    let head = r.read_u8()?;
    let subject = head & SUBJECT_MASK;
    let outline = match head >> TAG_SHIFT {
        HEALED_UNSAID => Outline::Healed {
            target: check_slot(subject)?,
            source: read_code(r, ChangeSource::from_raw)?,
        },
        MP_RESTORED_UNSAID => Outline::MpRestored {
            target: check_slot(subject)?,
            source: read_code(r, ChangeSource::from_raw)?,
        },
        ITEM_USED_UNSAID => Outline::ItemUsed {
            actor: check_item_slot(subject)?,
            item_id: r.read_u8()?,
        },
        tag => return read_told(r, tag, subject).map(ShownEvent::Told),
    };
    Ok(ShownEvent::Outlined(outline))
}

fn read_told(r: &mut Reader<'_>, tag: u8, subject: u8) -> Result<LogEvent, ProtoError> {
    match tag {
        SIDE_EFFECT_CHANGED => {
            let packed = r.read_u8()?;
            Ok(LogEvent::SideEffectChanged {
                side: check_side(subject)?,
                effect: decode(SideEffect::from_raw(packed & !FLAG), packed)?,
                active: packed & FLAG != 0,
            })
        }
        ITEM_USED => Ok(LogEvent::ItemUsed {
            actor: check_item_slot(subject)?,
            item_id: r.read_u8()?,
            consumed: r.read_bool()?,
        }),
        TURN_ENDED if subject == 0 => Ok(LogEvent::TurnEnded {
            turn: r.read_u16()?,
        }),
        BATTLE_ENDED => Ok(LogEvent::BattleEnded {
            winner: winner_from_code(subject)?,
        }),
        FAINTED => Ok(LogEvent::Fainted {
            target: check_slot(subject)?,
        }),
        REVIVED => Ok(LogEvent::Revived {
            target: check_slot(subject)?,
        }),
        LEFT => Ok(LogEvent::Left {
            target: check_slot(subject)?,
        }),
        tag @ ..=REFLECTED => read_action_event(r, tag, check_slot(subject)?),
        tag => read_state_event(r, tag, check_slot(subject)?),
    }
}

fn read_action_event(r: &mut Reader<'_>, tag: u8, slot: u8) -> Result<LogEvent, ProtoError> {
    match tag {
        ACTION_STARTED => {
            let (target, kind) = read_action(r)?;
            Ok(LogEvent::ActionStarted {
                actor: slot,
                target,
                kind,
            })
        }
        ACTION_LOST => Ok(LogEvent::ActionLost {
            actor: slot,
            cause: read_code(r, LostCause::from_raw)?,
        }),
        DAMAGED => {
            let amount = r.read_u16()?;
            let packed = r.read_u8()?;
            Ok(LogEvent::Damaged {
                target: slot,
                amount,
                source: decode(ChangeSource::from_raw(packed & !FLAG), packed)?,
                critical: packed & FLAG != 0,
            })
        }
        MISSED => Ok(LogEvent::Missed {
            target: slot,
            cause: read_code(r, MissCause::from_raw)?,
        }),
        HEALED => Ok(LogEvent::Healed {
            target: slot,
            amount: r.read_u16()?,
            source: read_code(r, ChangeSource::from_raw)?,
        }),
        MP_CHANGED => Ok(LogEvent::MpChanged {
            target: slot,
            delta: r.read_i16()?,
            source: read_code(r, ChangeSource::from_raw)?,
        }),
        REFLECTED => Ok(LogEvent::Reflected {
            from: slot,
            onto: check_slot(r.read_u8()?)?,
        }),
        _ => Err(ProtoError::InvalidEventTag(tag)),
    }
}

fn read_state_event(r: &mut Reader<'_>, tag: u8, slot: u8) -> Result<LogEvent, ProtoError> {
    let target = slot;
    match tag {
        EFFECT_GAINED => {
            let packed = r.read_u8()?;
            let effect = decode(Effect::from_raw(packed & EFFECT_MASK), packed)?;
            let level = check_level(effect, packed >> EFFECT_SHIFT)?;
            Ok(LogEvent::EffectGained {
                target,
                effect,
                level,
            })
        }
        EFFECT_LOST => {
            let packed = r.read_u8()?;
            Ok(LogEvent::EffectLost {
                target,
                effect: decode(Effect::from_raw(packed & EFFECT_MASK), packed)?,
                cause: decode(LossCause::from_raw(packed >> EFFECT_SHIFT), packed)?,
            })
        }
        STAGE_CHANGED => {
            let (stat, level) = unpack_stage_change(r.read_u8()?)?;
            Ok(LogEvent::StageChanged {
                target,
                stat,
                level,
            })
        }
        TENSION_CHANGED => Ok(LogEvent::TensionChanged {
            target,
            stage: check_tension(r.read_u8()?)?,
        }),
        SCOUT_ATTEMPTED => {
            let packed = r.read_u16()?;
            Ok(LogEvent::ScoutAttempted {
                target,
                chance_bp: check_chance(packed & !SCOUTED)?,
                succeeded: packed & SCOUTED != 0,
            })
        }
        _ => Err(ProtoError::InvalidEventTag(tag)),
    }
}

fn read_code<T>(r: &mut Reader<'_>, from_raw: fn(u8) -> Option<T>) -> Result<T, ProtoError> {
    let code = r.read_u8()?;
    decode(from_raw(code), code)
}

fn decode<T>(value: Option<T>, code: u8) -> Result<T, ProtoError> {
    value.ok_or(ProtoError::InvalidEventCode(code))
}

const fn check_level(effect: Effect, level: u8) -> Result<u8, ProtoError> {
    if level >= 1 && level <= effect.max_level() {
        Ok(level)
    } else {
        Err(ProtoError::InvalidEffectLevel(level))
    }
}

const fn check_tension(stage: u8) -> Result<u8, ProtoError> {
    if stage <= MAX_TENSION {
        Ok(stage)
    } else {
        Err(ProtoError::InvalidTension(stage))
    }
}

const fn check_chance(chance_bp: u16) -> Result<u16, ProtoError> {
    if chance_bp <= MAX_CHANCE_BP {
        Ok(chance_bp)
    } else {
        Err(ProtoError::InvalidChance(chance_bp))
    }
}

fn pack_stage_change(stat: StatKind, level: i8) -> Result<u8, ProtoError> {
    let index = STAGES
        .iter()
        .position(|&stage| stage == level)
        .and_then(|index| u8::try_from(index).ok())
        .ok_or(ProtoError::InvalidStageLevel(level))?;
    Ok(stat.as_u8() | (index << STAT_SHIFT))
}

fn unpack_stage_change(packed: u8) -> Result<(StatKind, i8), ProtoError> {
    let stat = decode(StatKind::from_raw(packed & STAT_MASK), packed)?;
    let level = STAGES.get(usize::from(packed >> STAT_SHIFT)).copied();
    Ok((stat, decode(level, packed)?))
}
