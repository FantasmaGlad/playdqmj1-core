pub mod ailments;
pub mod arms;
pub mod blows;
pub mod crowds;
pub mod doubts;
pub mod edges;
pub mod encores;
pub mod golden;
pub mod items;
pub mod lessons;
pub mod minded;
pub mod protections;
pub mod recovery;
pub mod relays;
pub mod stances;
pub mod turns;
pub mod watches;

use crate::fixture::Scene;

pub fn all() -> Vec<Scene> {
    let mut scenes = Vec::new();
    scenes.extend(ailments::all());
    scenes.extend(arms::all());
    scenes.extend(blows::all());
    scenes.extend(items::all());
    scenes.extend(protections::all());
    scenes.extend(recovery::all());
    scenes.extend(stances::all());
    scenes.extend(turns::all());
    scenes.extend(edges::all());
    scenes.extend(crowds::all());
    scenes.extend(minded::all());
    scenes.extend(doubts::all());
    scenes.extend(relays::all());
    scenes.extend(encores::all());
    scenes.extend(watches::all());
    scenes.extend(lessons::all());
    scenes.push(golden::battle());
    scenes
}
