use playdqmj1_sim::{BattleOrder, FighterSpec, FoeScript, Traits};

use crate::fixture::aims::AIMS;
use crate::fixture::catalog::{SET_APART, SKILLS};
use crate::fixture::{Scene, attack, cast, defend, fighter};

const WISDOMS: [u16; 4] = [10, 200, 500, 800];
const INSTINCTS: [u8; 2] = [1, 2];
const LESSON: usize = 6;
const SET_ASIDE: [u8; 7] = [30, 31, 38, 41, 81, 244, 245];
const STEALING_SKILLS: [u8; 2] = [110, 111];
const STANCES: [u8; 9] = [69, 147, 148, 149, 179, 66, 220, 173, 180];
const ALLY: u8 = 1;
const FOE: u8 = 2;

pub fn all() -> Vec<Scene> {
    let mut scenes = Vec::new();
    for side in [FOE, ALLY] {
        let skills = aimed_at(side);
        for (index, lesson) in skills.chunks(LESSON).enumerate() {
            for (wit, wisdom) in WISDOMS.into_iter().enumerate() {
                let name = format!("crowd_{side}_{index}_wit_{wit}");
                scenes.push(crowd(name.leak(), lesson, side, wisdom));
            }
            for instinct in INSTINCTS {
                let name = format!("crowd_{side}_{index}_instinct_{instinct}");
                scenes.push(mirrored(name.leak(), lesson, side, instinct));
            }
        }
    }
    scenes
}

fn aimed_at(side: u8) -> Vec<u8> {
    let known = |id: u8| AIMS.iter().any(|(aimed, ..)| *aimed == id);
    let mut skills: Vec<u8> = SKILLS
        .iter()
        .filter(|row| row.side == side && row.id != 0 && known(row.id))
        .map(|row| row.id)
        .collect();
    skills.retain(|id| !SET_ASIDE.contains(id) && !SET_APART.contains(id));
    skills
}

fn caster(lesson: &[u8], wisdom: u16) -> FighterSpec {
    FighterSpec {
        max_hp: 900,
        max_mp: 999,
        attack: 260,
        agility: 10,
        wisdom,
        ..fighter(lesson)
    }
}

fn witness(place: u8) -> FighterSpec {
    let own = [
        (640, 300, 90, 40, 0, 2),
        (910, 180, 260, 120, Traits::METAL_BODY, 8),
    ][usize::from(place & 1)];
    let (max_hp, attack, defense, wisdom, traits, family) = own;
    let stances = STANCES
        .iter()
        .copied()
        .filter(|id| ![148, 220].contains(id));
    let mut skills: Vec<u8> = stances.chain([1, 32, 72]).collect();
    skills.sort_unstable();
    FighterSpec {
        family,
        max_hp,
        max_mp: 300 + u16::from(place) * 60,
        attack,
        defense,
        agility: 400,
        wisdom,
        resistances: core::array::from_fn(|element| {
            [1, 3, 0, 5, 2, 4][(element + usize::from(place)) % 6]
        }),
        traits: Traits::from_bits(traits).unwrap_or_default(),
        ..fighter(&skills)
    }
}

fn victim() -> FighterSpec {
    FighterSpec {
        max_hp: 1,
        defense: 1,
        agility: 0,
        ..fighter(&[])
    }
}

fn stance(slot: u8, turn: usize) -> BattleOrder {
    match STANCES[(turn * 2 + usize::from(slot)) % STANCES.len()] {
        148 => defend(slot),
        220 => crate::fixture::order(slot, slot, playdqmj1_sim::ActionKind::PsycheUp),
        skill => cast(slot, skill, slot),
    }
}

fn play(scene: Scene, lesson: &[u8], own: u8, side: u8) -> Scene {
    let other = 4 - own;
    let fallen = if side == FOE { other } else { own };
    let killer = if side == FOE { own + 1 } else { other + 1 };
    let mut scene = scene.turn(&[attack(killer, fallen)]);
    for (turn, &skill) in lesson.iter().enumerate() {
        if scene.is_over() {
            break;
        }
        let mut orders = vec![cast(own + 2, skill, fallen)];
        for slot in [own, own + 1, other, other + 1, other + 2] {
            orders.push(stance(slot, turn));
        }
        let state = scene.play().map(|report| report.state);
        orders.retain(|order| {
            let view = state
                .as_ref()
                .ok()
                .and_then(|state| state.foe_view(order.actor));
            order.actor != fallen && view.is_some_and(|view| view.alive)
        });
        scene = scene.turn(&orders);
    }
    scene
}

fn crowd(name: &'static str, lesson: &[u8], side: u8, wisdom: u16) -> Scene {
    let own = vec![
        if side == ALLY { victim() } else { witness(2) },
        witness(3),
        caster(lesson, wisdom),
    ];
    let foes = vec![
        if side == FOE { victim() } else { witness(4) },
        witness(5),
        witness(6),
    ];
    let seed = (u32::from(wisdom), 0x6C07_8965 ^ u32::from(lesson[0]) << 16);
    let mut scene = Scene::new(name, seed, [own, foes]);
    scene.judged = true;
    play(scene, lesson, 0, side)
}

fn mirrored(name: &'static str, lesson: &[u8], side: u8, instinct: u8) -> Scene {
    let lesson: Vec<u8> = lesson
        .iter()
        .copied()
        .filter(|id| !STEALING_SKILLS.contains(id))
        .collect();
    let mut scene = crowd(name, &lesson, side, 200).in_solo();
    scene.teams.reverse();
    scene.turns.clear();
    let script = FoeScript {
        instinct,
        ..FoeScript::default()
    };
    scene.scripts = vec![script; 3];
    play(scene, &lesson, 4, side)
}
