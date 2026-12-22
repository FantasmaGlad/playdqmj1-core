use playdqmj1_sim::{ActionKind, ChangeSource, Effect, LogEvent, LossCause, LostCause, MissCause};

use super::{Fault, IDLE, Scene};

pub fn events(scene: &Scene, turn: usize) -> Result<Vec<LogEvent>, Fault> {
    let report = scene.play()?;
    let (_, log) = report.turns.get(turn).ok_or("missing turn")?;
    Ok(log.as_slice().to_vec())
}

pub fn lost(actor: u8, cause: LostCause) -> LogEvent {
    LogEvent::ActionLost { actor, cause }
}

pub fn missed(target: u8, cause: MissCause) -> LogEvent {
    LogEvent::Missed { target, cause }
}

pub fn ended(target: u8, effect: Effect, cause: LossCause) -> LogEvent {
    LogEvent::EffectLost {
        target,
        effect,
        cause,
    }
}

pub fn gained(target: u8, effect: Effect, level: u8) -> LogEvent {
    LogEvent::EffectGained {
        target,
        effect,
        level,
    }
}

pub fn hit(target: u8, amount: u16, source: ChangeSource) -> LogEvent {
    LogEvent::Damaged {
        target,
        amount,
        source,
        critical: false,
    }
}

pub fn started(actor: u8, target: u8, kind: ActionKind) -> LogEvent {
    LogEvent::ActionStarted {
        actor,
        target,
        kind,
    }
}

pub fn actors(events: &[LogEvent]) -> Vec<u8> {
    events
        .iter()
        .filter_map(|event| match event {
            LogEvent::ActionStarted { actor, kind, .. } if *kind != ActionKind::Skill(IDLE) => {
                Some(*actor)
            }
            _ => None,
        })
        .collect()
}
