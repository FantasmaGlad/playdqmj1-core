use playdqmj1_sim::RULES_VERSION;

use crate::fixture::Fault;

const OBSERVED: &str = include_str!("observed.txt");
const VERSIONS: &str = include_str!("versions.txt");

fn fingerprint(text: &str) -> u64 {
    text.lines()
        .flat_map(|line| line.bytes().chain(*b"\n"))
        .fold(0xCBF2_9CE4_8422_2325, |digest, byte| {
            (digest ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01B3)
        })
}

fn recorded(text: &str) -> Result<Vec<(u16, u64)>, Fault> {
    text.lines()
        .map(|line| {
            let (version, digest) = line.split_once(' ').ok_or("malformed version")?;
            Ok((version.parse()?, u64::from_str_radix(digest, 16)?))
        })
        .collect()
}

#[test]
fn the_rules_change_version_with_the_observed_battles() -> Result<(), Fault> {
    let current = (RULES_VERSION, fingerprint(OBSERVED));
    assert_eq!(
        recorded(VERSIONS)?.last(),
        Some(&current),
        "{RULES_VERSION} {:016x} is not the last line of versions.txt",
        current.1
    );
    Ok(())
}

#[test]
fn a_version_never_serves_twice() -> Result<(), Fault> {
    let versions = recorded(VERSIONS)?;
    for pair in versions.windows(2) {
        assert!(pair[0].0 < pair[1].0, "{pair:?}");
        assert_ne!(pair[0].1, pair[1].1, "{pair:?}");
    }
    Ok(())
}
