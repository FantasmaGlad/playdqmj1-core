use playdqmj1_proto::{Outline, ShownEvent};
use playdqmj1_sim::LogEvent;

use crate::events::first_byte;
use crate::fixture::{LOG, TestResult};

const TITLES: &str = include_str!("tags.txt");
const TAGS: std::ops::Range<usize> = 0..22;

const fn title(event: ShownEvent) -> &'static str {
    match event {
        ShownEvent::Told(event) => told_title(event),
        ShownEvent::Outlined(Outline::Healed { .. }) => "outline of an HP recovery",
        ShownEvent::Outlined(Outline::MpRestored { .. }) => "outline of an MP recovery",
        ShownEvent::Outlined(Outline::ItemUsed { .. }) => "outline of an item used",
    }
}

const fn told_title(event: LogEvent) -> &'static str {
    match event {
        LogEvent::ActionStarted { .. } => "action started",
        LogEvent::ActionLost { .. } => "action lost",
        LogEvent::Damaged { .. } => "damaged",
        LogEvent::Missed { .. } => "missed",
        LogEvent::Healed { .. } => "HP recovered",
        LogEvent::MpChanged { .. } => "MP changed",
        LogEvent::Reflected { .. } => "reflected",
        LogEvent::EffectGained { .. } => "effect gained",
        LogEvent::EffectLost { .. } => "effect lost",
        LogEvent::StageChanged { .. } => "stage changed",
        LogEvent::TensionChanged { .. } => "tension changed",
        LogEvent::SideEffectChanged { .. } => "side effect changed",
        LogEvent::ItemUsed { .. } => "item used",
        LogEvent::ScoutAttempted { .. } => "scouting attempted",
        LogEvent::Fainted { .. } => "fainted",
        LogEvent::Revived { .. } => "revived",
        LogEvent::Left { .. } => "left",
        LogEvent::TurnEnded { .. } => "turn ended",
        LogEvent::BattleEnded { .. } => "battle ended",
    }
}

fn written_tags() -> TestResult<Vec<(usize, &'static str)>> {
    let mut tags = Vec::new();
    for line in TITLES.lines() {
        let (tag, title) = line
            .split_once(' ')
            .ok_or_else(|| format!("unreadable tag {line:?}"))?;
        tags.push((tag.parse()?, title));
    }
    Ok(tags)
}

#[test]
fn every_tag_keeps_its_event() -> TestResult {
    let mut tags = Vec::new();
    for event in LOG {
        for viewer in [0, 1] {
            let Some(shown) = ShownEvent::of(event, viewer) else {
                continue;
            };
            tags.push((usize::from(first_byte(viewer, event)? >> 3), title(shown)));
        }
    }
    tags.sort_unstable();
    tags.dedup();
    assert!(tags.iter().map(|(tag, _)| *tag).eq(TAGS));
    assert_eq!(written_tags()?, tags);
    Ok(())
}
