use std::fmt::Write as _;

use playdqmj1_sim::{
    BattleState, Effect, FighterSpec, LogEvent, MAX_VITALITY, MonsterView, StatKind,
};

use crate::fixture::{Fault, Scene};
use crate::scenes;

const OBSERVED: &str = include_str!("observed.txt");
const MEMBERS: [u8; 6] = [0, 1, 2, 4, 5, 6];

fn column(state: &BattleState, value: impl Fn(&MonsterView) -> u16) -> String {
    MEMBERS
        .map(|slot| {
            state
                .monster_view(slot)
                .map_or_else(|| "-".to_owned(), |view| value(&view).to_string())
        })
        .join(" ")
}

fn conditions(state: &BattleState) -> Result<Vec<String>, Fault> {
    let mut parts = Vec::new();
    for slot in MEMBERS {
        let Some(view) = state.monster_view(slot) else {
            continue;
        };
        if view.tension != 0 {
            parts.push(format!("{slot} tension {}", view.tension));
        }
        for active in view.effects.iter() {
            let mut part = format!("{slot} {:?}", active.effect);
            write!(part, " {}:{}", active.level, active.turns)?;
            parts.push(part);
        }
        for &stat in StatKind::ALL {
            let shift = view.stages.get(stat);
            if shift.level != 0 {
                parts.push(format!("{slot} {stat:?} {}:{}", shift.level, shift.turns));
            }
        }
        if let Some(learned) = state.learned_skill(slot) {
            parts.push(format!("{slot} learned {learned}"));
        }
    }
    for side in [0, 1] {
        if state.side_view(side).is_some_and(|view| view.headwind) {
            parts.push(format!("side {side} headwind"));
        }
    }
    Ok(parts)
}

fn snapshot(state: &BattleState, draws: u32) -> Result<String, Fault> {
    let health = column(state, |view| view.hp);
    let mana = column(state, |view| view.mp);
    let conditions = conditions(state)?.join(", ");
    Ok(format!("{health} | {mana} | {draws} | {conditions}")
        .trim_end()
        .to_owned())
}

#[test]
fn every_scene_reproduces_the_observed_battle() -> Result<(), Fault> {
    let scenes = scenes::all();
    let blocks: Vec<&str> = OBSERVED.split('[').skip(1).collect();
    assert_eq!(scenes.len(), blocks.len());
    for (scene, block) in scenes.iter().zip(blocks) {
        let (name, expected) = block.split_once("]\n").ok_or("malformed block")?;
        assert_eq!(scene.name, name);
        assert_eq!(scene.turns.len(), expected.lines().count(), "{name}");
        for (index, expected) in expected.lines().enumerate() {
            let report = scene.up_to(index + 1).play()?;
            let (summary, _) = report.turns.last().ok_or("no turn")?;
            let turn = u16::try_from(index + 1)?;
            assert_eq!(summary.turn, turn, "{name}");
            assert_eq!(summary.digest, report.state.state_digest(), "{name}");
            let seen = snapshot(&report.state, summary.draws)?;
            assert_eq!(seen, expected, "{name}, turn {turn}");
        }
    }
    Ok(())
}

#[derive(Clone, Default)]
struct Track {
    hp: u16,
    mp: u16,
    max: (u16, u16),
    tension: u8,
    effects: Vec<(Effect, u8)>,
    stages: Vec<(StatKind, i8)>,
    alive: bool,
}

impl Track {
    fn new(spec: &FighterSpec) -> Self {
        Self {
            hp: spec.max_hp,
            mp: spec.max_mp,
            max: (spec.max_hp, spec.max_mp),
            alive: true,
            ..Self::default()
        }
    }

    fn revive(&mut self) {
        *self = Self {
            mp: self.mp,
            max: self.max,
            alive: true,
            ..Self::default()
        };
    }
}

fn follow(tracks: &mut [Track], event: LogEvent) {
    match event {
        LogEvent::Damaged { target, amount, .. } => {
            let track = &mut tracks[usize::from(target)];
            track.hp = track.hp.saturating_sub(amount);
        }
        LogEvent::Healed { target, amount, .. } => {
            let track = &mut tracks[usize::from(target)];
            track.hp = (track.hp + amount).min(track.max.0);
        }
        LogEvent::MpChanged { target, delta, .. } => {
            let track = &mut tracks[usize::from(target)];
            track.mp = track.mp.saturating_add_signed(delta).min(track.max.1);
        }
        LogEvent::EffectGained {
            target,
            effect,
            level,
        } => {
            let effects = &mut tracks[usize::from(target)].effects;
            effects.retain(|(held, _)| *held != effect);
            effects.push((effect, level));
        }
        LogEvent::EffectLost { target, effect, .. } => {
            tracks[usize::from(target)]
                .effects
                .retain(|(held, _)| *held != effect);
        }
        LogEvent::StageChanged {
            target,
            stat,
            level,
        } => {
            let stages = &mut tracks[usize::from(target)].stages;
            stages.retain(|(held, _)| *held != stat);
            if level != 0 {
                stages.push((stat, level));
            }
        }
        LogEvent::TensionChanged { target, stage } => tracks[usize::from(target)].tension = stage,
        LogEvent::Fainted { target } => {
            tracks[usize::from(target)].alive = false;
            tracks[usize::from(target)].hp = 0;
        }
        LogEvent::Left { target } => tracks[usize::from(target)].alive = false,
        LogEvent::Revived { target } => tracks[usize::from(target)].revive(),
        _ => {}
    }
}

fn check_track(scene: &Scene, track: &Track, view: &MonsterView, alive: bool) {
    let name = scene.name;
    let slot = view.slot;
    let mut effects = track.effects.clone();
    effects.sort_by_key(|(effect, _)| effect.as_u8());
    let held: Vec<_> = view
        .effects
        .iter()
        .map(|active| (active.effect, active.level))
        .collect();
    let mut stages = track.stages.clone();
    stages.sort_by_key(|(stat, _)| stat.as_u8());
    let shown: Vec<_> = StatKind::ALL
        .iter()
        .map(|&stat| (stat, view.stages.get(stat).level))
        .filter(|(_, level)| *level != 0)
        .collect();
    assert_eq!(
        (track.hp, track.mp),
        (view.hp, view.mp),
        "{name} slot {slot}"
    );
    assert_eq!(track.alive, alive, "{name} slot {slot}");
    assert_eq!(track.tension, view.tension, "{name} slot {slot}");
    assert_eq!(effects, held, "{name} slot {slot}");
    assert_eq!(stages, shown, "{name} slot {slot}");
    assert!(view.hp <= view.max_hp && view.max_hp <= MAX_VITALITY);
    assert!(view.mp <= view.max_mp && view.max_mp <= MAX_VITALITY);
}

#[test]
fn the_log_alone_rebuilds_the_public_state() -> Result<(), Fault> {
    for scene in scenes::all() {
        let mut tracks = vec![Track::default(); 8];
        for (side, team) in scene.teams.iter().enumerate() {
            for (member, spec) in team.iter().enumerate() {
                tracks[side * 4 + member] = Track::new(spec);
            }
        }
        for count in 1..=scene.turns.len() {
            let report = scene.up_to(count).play()?;
            let (_, log) = report.turns.last().ok_or("no turn")?;
            for event in log.as_slice() {
                follow(&mut tracks, *event);
            }
            for slot in MEMBERS {
                if let (Some(view), Some(foe)) =
                    (report.state.monster_view(slot), report.state.foe_view(slot))
                {
                    check_track(&scene, &tracks[usize::from(slot)], &view, foe.alive);
                }
            }
        }
    }
    Ok(())
}

#[test]
fn two_identical_battles_share_their_log_and_digest() -> Result<(), Fault> {
    let first = scenes::golden::battle().play()?;
    let second = scenes::golden::battle().play()?;
    assert_eq!(first.state, second.state);
    assert_eq!(first.turns, second.turns);
    let digests: Vec<u64> = first.turns.iter().map(|(turn, _)| turn.digest).collect();
    assert_eq!(digests, GOLDEN_DIGESTS);
    Ok(())
}

const GOLDEN_DIGESTS: [u64; 4] = [
    4_212_923_066_864_172_776,
    2_832_669_037_238_580_063,
    10_290_184_005_593_803_415,
    3_717_525_165_151_147_203,
];
