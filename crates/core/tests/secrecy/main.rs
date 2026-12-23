mod duel;
mod fork;
mod tables;

use std::collections::{BTreeMap, BTreeSet};

use playdqmj1_core::proto::{SPECTATOR_SIDE, TURN_DIGEST_LEN};
use playdqmj1_core::sim::{ChangeSource, LogEvent};

use duel::Duel;
use fork::{Cause, explain_fork, first_unlike_line};
use tables::Tables;

type Fault = Box<dyn std::error::Error>;

const DIGEST_AT: usize = 8 + 8 + 2;
const TURNS: usize = 60;
const BATTLES: u8 = 250;
const MAX_FORKS: usize = 180;
const MAX_DRIFTS: usize = 5;
const OUTLINES: [&str; 7] = [
    "HP Action",
    "HP Reflection",
    "HP Regeneration",
    "HP Trait",
    "MP Absorption",
    "MP Action",
    "item",
];

fn split_digest(frame: &[u8]) -> (Vec<u8>, &[u8]) {
    let (head, rest) = frame.split_at(DIGEST_AT);
    let (digest, tail) = rest.split_at(TURN_DIGEST_LEN);
    ([head, tail].concat(), digest)
}

#[derive(Default)]
struct Tally {
    turns: usize,
    unlike: usize,
    ended: usize,
    forks: BTreeMap<Cause, usize>,
    ripostes: usize,
    outlines: BTreeSet<String>,
}

const fn is_riposte(event: LogEvent) -> bool {
    matches!(
        event,
        LogEvent::Damaged {
            source: ChangeSource::Riposte,
            ..
        }
    )
}

impl Tally {
    fn forked(&self) -> usize {
        self.forks.values().sum()
    }
}

fn compare(duel: &mut Duel<'_>, tally: &mut Tally) -> Result<(), Fault> {
    let [plain, veiled] = duel.opening()?;
    assert_eq!(plain, veiled);
    for _ in 0..TURNS {
        let [plain, veiled] = duel.play_turn()?;
        if let Some(at) = first_unlike_line(&plain, &veiled) {
            let cause = explain_fork(&plain, &veiled, at)?;
            *tally.forks.entry(cause).or_default() += 1;
            return Ok(());
        }
        let (bytes, digest) = split_digest(&plain.frame);
        let (veiled_bytes, veiled_digest) = split_digest(&veiled.frame);
        assert_eq!(bytes, veiled_bytes, "{:?}", plain.log);
        assert_ne!(digest, veiled_digest);
        tally.turns += 1;
        tally.unlike += usize::from(plain.log != veiled.log);
        tally.ripostes += plain.log.iter().filter(|&&event| is_riposte(event)).count();
        tally.outlines.extend(plain.outlines);
        if duel.is_over() {
            tally.ended += 1;
            return Ok(());
        }
    }
    Ok(())
}

#[test]
fn two_hidden_states_send_an_opponent_the_same_bytes() -> Result<(), Fault> {
    let tables = Tables::new();
    let rules = tables.rules()?;
    let mut causes = BTreeSet::new();
    for (viewer, veiled) in [
        (0, [false, true]),
        (1, [true, false]),
        (SPECTATOR_SIDE, [true, true]),
    ] {
        let mut tally = Tally::default();
        for battle in 0..BATTLES {
            compare(&mut Duel::new(&rules, battle, viewer, veiled)?, &mut tally)?;
        }
        assert_eq!(tally.ended + tally.forked(), usize::from(BATTLES));
        assert!(tally.forked() <= MAX_FORKS, "{viewer}: {:?}", tally.forks);
        let drifted = tally.forks.get(&Cause::DiceFollowAim);
        assert!(drifted <= Some(&MAX_DRIFTS), "{viewer}: {drifted:?}");
        assert!(tally.ripostes >= 500, "{viewer}: {}", tally.ripostes);
        assert!(tally.turns >= 1_000, "{viewer}: {}", tally.turns);
        assert!(tally.unlike >= 1_000, "{viewer}: {}", tally.unlike);
        assert!(tally.ended >= 50, "{viewer}: {}", tally.ended);
        assert!(tally.outlines.iter().eq(OUTLINES), "{:?}", tally.outlines);
        causes.extend(tally.forks.into_keys());
    }
    assert!(causes.into_iter().eq(Cause::ALL));
    Ok(())
}
