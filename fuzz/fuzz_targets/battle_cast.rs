#![no_main]

use libfuzzer_sys::fuzz_target;
use playdqmj1_core::formats::tables::master::{
    BTL_MSTR_MAGIC, BattleMasterTable, FLD_MSTR_MAGIC, FieldMasterTable, MASTER_ITEM_RULES_LEN,
    MasterItemRules,
};
use playdqmj1_core::formats::tables::monster::{
    BTL_ENMY_MAGIC, BattleEnemyTable, ENMY_KIND_MAGIC, MonsterSpeciesTable,
};
use playdqmj1_core::formats::tables::pattern::{
    MSTR_PTN_MAGIC, MasterPatternTable, TEAM_CANDIDATES, TEAM_PLACES, TeamPattern,
};
use playdqmj1_core::sim::PrngState;
use playdqmj1_core::sim::cast::{BattleCast, BattleKind, DrawnTeam, Gender};

const FORCED: [Option<Gender>; 4] = [
    None,
    Some(Gender::Positive),
    Some(Gender::Negative),
    Some(Gender::Neutral),
];
const RECORDS: u8 = 16;
const KINDS: [BattleKind; 6] = [
    BattleKind::Encounter,
    BattleKind::RovingMaster,
    BattleKind::Arena,
    BattleKind::MasterChallenge,
    BattleKind::Boss,
    BattleKind::MasterEvent,
];

fn magic_table(magic: [u8; 4], stride: usize, count: u8, data: &[u8]) -> Vec<u8> {
    let len = usize::from(count) * stride;
    let mut out = magic.to_vec();
    out.extend_from_slice(&u32::from(count).to_le_bytes());
    out.extend(data.iter().copied().cycle().take(len));
    out
}

fn check_draw(pattern: &TeamPattern<'_>, prng: &mut PrngState) {
    let drawn = usize::from(pattern.size());
    let before = prng.counter;
    let team = DrawnTeam::draw(pattern, || prng.next_u32());
    assert_eq!(team.sheets().len(), drawn);
    let imposed = |place| pattern.imposed(place);
    let free = (0..drawn).filter(|&place| imposed(place).is_none()).count();
    assert!(prng.counter.wrapping_sub(before) as usize <= free);
    let candidates = (0..TEAM_CANDIDATES).filter_map(|rank| pattern.candidate(rank));
    let candidates: Vec<_> = candidates.collect();
    for (place, sheet) in team.sheets().iter().enumerate() {
        match imposed(place) {
            Some(rank) => assert_eq!(*sheet, candidates[rank].sheet),
            None => assert!(*sheet == 0 || candidates.iter().any(|c| c.sheet == *sheet)),
        }
    }
}

fn fuzz_raw(data: &[u8]) {
    let _ = FieldMasterTable::parse(data);
    let _ = BattleMasterTable::parse(data);
    let _ = MasterItemRules::parse(data);
    if let Ok(patterns) = MasterPatternTable::parse(data) {
        assert!(
            patterns
                .iter()
                .all(|p| usize::from(p.size()) <= TEAM_PLACES)
        );
    }
}

fn fuzz_rules(data: &[u8]) {
    let bytes: Vec<u8> = data
        .iter()
        .copied()
        .cycle()
        .take(MASTER_ITEM_RULES_LEN)
        .collect();
    let rules = MasterItemRules::parse(&bytes).ok();
    for rule in 0..=u8::MAX {
        let written = bytes.as_chunks::<2>().0.get(usize::from(rule));
        let items = rules.and_then(|rules| rules.items(rule));
        assert_eq!(items.as_ref(), written);
    }
}

fn fuzz_cast(master: u8, count: u8, data: &[u8], prng: &mut PrngState) {
    let species = magic_table(ENMY_KIND_MAGIC, 136, RECORDS, data);
    let mut enemies = magic_table(BTL_ENMY_MAGIC, 88, RECORDS, data);
    for record in enemies[8..].as_chunks_mut::<88>().0 {
        record[0] %= RECORDS + 1;
        record[1] = 0;
        record[0x32] &= 7;
    }
    let field = magic_table(FLD_MSTR_MAGIC, 4, count, data);
    let battle = magic_table(BTL_MSTR_MAGIC, 20, count, data);
    let mut patterns = magic_table(MSTR_PTN_MAGIC, 26, count, data);
    for record in patterns[8..].as_chunks_mut::<26>().0 {
        record[0] &= 3;
        for imposed in &mut record[1..4] {
            *imposed = if *imposed & 8 == 0 {
                u8::MAX
            } else {
                *imposed % 5
            };
        }
        for candidate in 0..TEAM_CANDIDATES {
            record[14 + candidate * 2] %= RECORDS + 1;
            record[15 + candidate * 2] = 0;
        }
    }
    let tables = (
        MonsterSpeciesTable::parse(&species),
        BattleEnemyTable::parse(&enemies),
        FieldMasterTable::parse(&field),
        BattleMasterTable::parse(&battle),
        MasterPatternTable::parse(&patterns),
    );
    let (Ok(species), Ok(enemies), Ok(field_masters), Ok(battle_masters), Ok(patterns)) = tables
    else {
        unreachable!("synthetic tables are well formed");
    };
    for pattern in patterns.iter() {
        check_draw(&pattern, prng);
        let cast = BattleCast {
            species,
            enemies,
            field_masters,
            battle_masters,
            patterns,
        };
        let team = DrawnTeam::draw(&pattern, || prng.next_u32());
        let _ = cast.draw_team(master, || prng.next_u32());
        let forced = FORCED[prng.counter as usize % FORCED.len()];
        for kind in KINDS {
            if let Ok(line) = cast.line_up(kind, master, &team, forced, || prng.next_u32()) {
                assert_eq!(line.opponents().count(), team.sheets().len());
                assert_eq!(line.master.is_some(), kind.has_master());
                assert!(line.opponents().all(|o| o.hp > 0));
                if matches!(kind, BattleKind::Encounter | BattleKind::RovingMaster) {
                    let obeys = |gender| forced.is_none_or(|forced| forced == gender);
                    assert!(line.opponents().all(|o| obeys(o.gender)));
                }
                let named = line.opponents().filter(|o| o.name.is_some()).count();
                assert_eq!(
                    named,
                    if kind.has_master() {
                        line.opponents().count()
                    } else {
                        0
                    }
                );
            }
        }
    }
}

fuzz_target!(|data: &[u8]| {
    let [master, count, counter, value, body @ ..] = data else {
        return;
    };
    if body.is_empty() {
        return;
    }
    let mut prng = PrngState::new(u32::from(*counter), u32::from(*value) * 0x0101_0101);
    fuzz_raw(body);
    fuzz_rules(body);
    fuzz_cast(master & 3, count & 3, body, &mut prng);
});
