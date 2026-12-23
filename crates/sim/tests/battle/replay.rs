use std::fmt::Write as _;

use playdqmj1_sim::{
    BattleLog, BattleState, Effect, FighterSpec, LogEvent, MAX_VITALITY, MonsterView, SideView,
    StatKind, Traits, resolve_turn, score_skill,
};

use crate::fixture::minds::judgement;
use crate::fixture::tables::Tables;
use crate::fixture::{Fault, Scene, attack, cast, defend, fighter};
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

fn judged(scene: &Scene, turn: usize, state: &BattleState) -> Result<String, Fault> {
    let tables = Tables::synthetic();
    let (rules, minds) = (tables.rules()?, tables.minds()?);
    let mut text = String::new();
    if let Some(asked) = judgement(scene, turn, state) {
        write!(text, " | {} thinks", asked.slot)?;
        for skill in asked.skills {
            let mut state = *state;
            let before = state.generator().counter;
            let seen = score_skill(&mut state, asked.slot, asked.mind, skill, &minds, &rules)?;
            let score = seen.score.unwrap_or(i16::MIN);
            let draws = state.generator().counter.wrapping_sub(before);
            write!(text, " {score}:{draws}")?;
        }
    }
    Ok(text)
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
            let turn = u16::try_from(index)?;
            assert_eq!(summary.turn, turn, "{name}");
            assert_eq!(summary.digest, report.state.state_digest(), "{name}");
            let seen = snapshot(&report.state, summary.draws)?;
            let seen = format!("{seen}{}", judged(scene, index, &report.state)?);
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

    fn reset(&mut self, alive: bool) {
        *self = Self {
            mp: self.mp,
            max: self.max,
            alive,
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
        LogEvent::Fainted { target } => tracks[usize::from(target)].reset(false),
        LogEvent::Left { target } => tracks[usize::from(target)].alive = false,
        LogEvent::Revived { target } => tracks[usize::from(target)].reset(true),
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
    15_681_277_981_465_293_612,
    14_506_109_966_503_284_964,
    13_725_927_929_557_432_481,
    6_427_072_207_516_958_162,
];

fn digest_after(scene: &Scene, tables: &Tables) -> Result<(BattleState, u64), Fault> {
    let rules = tables.rules()?;
    let mut state = scene.start()?;
    for orders in &scene.turns {
        resolve_turn(&mut state, orders, &rules, &mut BattleLog::new())?;
    }
    Ok((state, state.state_digest()))
}

#[test]
fn the_digest_covers_a_learned_skill() -> Result<(), Fault> {
    let mut tables = Tables::synthetic();
    tables.damage.copy_within(9 * 8..10 * 8, 10 * 8);
    tables.tokugi.copy_within(9 * 40..10 * 40, 10 * 40);
    tables.aims_by_wit.copy_within(9 * 5..10 * 5, 10 * 5);
    let lesson = |skill| {
        let pupil = FighterSpec {
            agility: 900,
            ..fighter(&[197])
        };
        Scene::new(
            "lesson",
            (81, 0x1D1D_1D1D),
            [vec![fighter(&[9, 10])], vec![pupil]],
        )
        .turn(&[cast(4, 197, 4), cast(0, skill, 4)])
        .turn(&[defend(0), defend(4)])
    };
    let (first, digest) = digest_after(&lesson(9), &tables)?;
    let (second, other) = digest_after(&lesson(10), &tables)?;
    let (first, second) = (first.monster_view(4), second.monster_view(4));
    assert_eq!(first.and_then(|view| view.learned_skill), Some(9));
    assert_eq!(second.and_then(|view| view.learned_skill), Some(10));
    let forget = |view: Option<MonsterView>| {
        view.map(|view| MonsterView {
            learned_skill: None,
            ..view
        })
    };
    assert_eq!(forget(first), forget(second));
    assert_ne!(digest, other);
    Ok(())
}

#[test]
fn the_digest_covers_the_conditions_of_a_side() -> Result<(), Fault> {
    let doomed = FighterSpec {
        max_hp: 1,
        agility: 0,
        ..fighter(&[])
    };
    let bare = SideView::default();
    for (skill, expected) in [
        (
            172,
            SideView {
                sealed: true,
                ..bare
            },
        ),
        (
            178,
            SideView {
                headwind: true,
                ..bare
            },
        ),
        (
            180,
            SideView {
                interceptor: Some(0),
                ..bare
            },
        ),
    ] {
        let swift = FighterSpec {
            agility: 999,
            ..fighter(&[skill])
        };
        let scene = Scene::new(
            "victory",
            (82, 0x1E1E_1E1E),
            [vec![swift, fighter(&[])], vec![doomed]],
        )
        .turn(&[
            cast(0, skill, if skill == 172 { 4 } else { 0 }),
            attack(1, 4),
            defend(4),
        ]);
        let lasting = Tables::synthetic();
        let mut idle = Tables::synthetic();
        idle.damage[usize::from(skill) * 8] = 180;
        let (first, digest) = digest_after(&scene, &lasting)?;
        let (second, other) = digest_after(&scene, &idle)?;
        assert_eq!(first.side_view(0), Some(expected));
        assert_eq!(second.side_view(0), Some(bare));
        assert_eq!(first.monster_view(1), second.monster_view(1));
        assert_ne!(digest, other, "{skill}");
    }
    Ok(())
}

#[test]
fn the_digest_covers_the_last_target() -> Result<(), Fault> {
    let mut tables = Tables::synthetic();
    tables.damage[29 * 8] = 180;
    let gesture = |target| {
        Scene::new(
            "gesture",
            (83, 0x2020_2020),
            [
                vec![FighterSpec {
                    agility: 0,
                    ..fighter(&[29])
                }],
                vec![fighter(&[]); 2],
            ],
        )
        .turn(&[cast(0, 29, target)])
    };
    let (first, digest) = digest_after(&gesture(4), &tables)?;
    let (second, other) = digest_after(&gesture(5), &tables)?;
    for slot in MEMBERS {
        assert_eq!(first.monster_view(slot), second.monster_view(slot));
    }
    assert_ne!(digest, other);
    Ok(())
}

#[test]
fn the_digest_covers_every_field_of_a_fighter() -> Result<(), Fault> {
    let base = fighter(&[1]);
    let weak = |element: usize| {
        let mut resistances = base.resistances;
        resistances[element] = 0;
        resistances
    };
    let altered = [
        base,
        FighterSpec {
            species_id: 2,
            ..base
        },
        FighterSpec { family: 6, ..base },
        FighterSpec { level: 21, ..base },
        FighterSpec {
            max_hp: 401,
            ..base
        },
        FighterSpec {
            max_mp: 201,
            ..base
        },
        FighterSpec {
            attack: 121,
            ..base
        },
        FighterSpec {
            defense: 101,
            ..base
        },
        FighterSpec {
            agility: 101,
            ..base
        },
        FighterSpec {
            wisdom: 201,
            ..base
        },
        FighterSpec {
            resistances: weak(0),
            ..base
        },
        FighterSpec {
            resistances: weak(27),
            ..base
        },
        FighterSpec {
            traits: Traits::from_bits(Traits::EVASIVE).ok_or("trait")?,
            ..base
        },
        FighterSpec { weapon: 1, ..base },
        fighter(&[2]),
        fighter(&[1, 2]),
    ];
    let mut digests = std::collections::BTreeSet::new();
    for spec in altered {
        let scene = Scene::new("field", (1, 1), [vec![spec], vec![base]]);
        digests.insert(scene.start()?.state_digest());
    }
    assert_eq!(digests.len(), altered.len());
    Ok(())
}
