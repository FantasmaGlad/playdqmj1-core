use playdqmj1_sim::{MemberFault, MonsterOrigin, RosterRules, TeamMember};

use crate::fixture::{
    ELDER, GIFT, HYBRID, INHERITED, MUTABLE, MUTATED, OWN, RECRUITED, SPROUT, TAUGHT, Tables,
    TestResult, WARDS, enemy, origin, strongest, verdict,
};

fn judged(rules: &RosterRules<'_>, origin: MonsterOrigin) -> TestResult<Result<(), MemberFault>> {
    let bred = MonsterOrigin {
        synthesis: 1,
        ..origin
    };
    let member = strongest(rules, bred)?;
    Ok(verdict(rules, &TeamMember { origin, ..member }))
}

fn weakest(rules: &RosterRules<'_>, origin: MonsterOrigin) -> TestResult<[u16; 6]> {
    let [low, _] = rules.stat_range(&origin, 0)?;
    Ok(low.to_array())
}

#[test]
fn a_recruit_is_at_least_as_old_as_the_youngest_entry_of_its_species() -> TestResult {
    let bytes = Tables::synthetic().bytes();
    let rules = bytes.rules()?;
    let at = |level, synthesis| origin(SPROUT, level, synthesis, &[(OWN, 0)]);
    assert_eq!(judged(&rules, at(3, 0))?, Err(MemberFault::Origin));
    assert_eq!(judged(&rules, at(4, 0))?, Ok(()));
    assert_eq!(judged(&rules, at(3, 1))?, Ok(()));
    Ok(())
}

#[test]
fn a_recruit_has_the_groups_of_one_entry_its_own_or_taught_ones() -> TestResult {
    let bytes = Tables::synthetic().bytes();
    let rules = bytes.rules()?;
    let with = |groups: &[u8], synthesis| {
        let groups: Vec<(u8, u8)> = groups.iter().map(|&group| (group, 0)).collect();
        judged(&rules, origin(SPROUT, 40, synthesis, &groups))
    };
    let accepted: [&[u8]; 7] = [
        &[OWN],
        &[RECRUITED],
        &[ELDER, WARDS],
        &[WARDS],
        &[TAUGHT],
        &[ELDER, TAUGHT, WARDS],
        &[TAUGHT, OWN],
    ];
    for groups in accepted {
        assert_eq!(with(groups, 0)?, Ok(()), "{groups:?}");
    }
    let refused: [&[u8]; 5] = [
        &[INHERITED],
        &[OWN, INHERITED],
        &[OWN, RECRUITED],
        &[RECRUITED, ELDER],
        &[OWN, TAUGHT, WARDS],
    ];
    for groups in refused {
        assert_eq!(with(groups, 0)?, Err(MemberFault::Origin), "{groups:?}");
        assert_eq!(with(groups, 1)?, Ok(()), "{groups:?}");
    }
    Ok(())
}

#[test]
fn the_level_and_the_groups_of_a_recruit_come_from_one_entry() -> TestResult {
    let bytes = Tables::synthetic().bytes();
    let rules = bytes.rules()?;
    let at = |level, group| judged(&rules, origin(SPROUT, level, 0, &[(group, 0)]));
    for (level, group, expected) in [
        (4, RECRUITED, Ok(())),
        (4, OWN, Ok(())),
        (4, TAUGHT, Ok(())),
        (4, ELDER, Err(MemberFault::Origin)),
        (19, WARDS, Err(MemberFault::Origin)),
        (20, ELDER, Ok(())),
        (20, RECRUITED, Ok(())),
    ] {
        assert_eq!(at(level, group)?, expected, "{level} {group}");
    }
    Ok(())
}

#[test]
fn a_species_without_an_entry_can_only_be_bred() -> TestResult {
    let bytes = Tables::synthetic().bytes();
    let rules = bytes.rules()?;
    let hybrid = |synthesis| origin(HYBRID, 50, synthesis, &[(OWN, 0)]);
    assert_eq!(judged(&rules, hybrid(0))?, Err(MemberFault::Origin));
    assert_eq!(rules.stat_range(&hybrid(0), 0), Err(MemberFault::Origin));
    assert_eq!(judged(&rules, hybrid(1))?, Ok(()));
    Ok(())
}

#[test]
fn a_monster_given_without_groups_keeps_none_until_it_is_bred() -> TestResult {
    let bytes = Tables::synthetic().bytes();
    let rules = bytes.rules()?;
    let bare = |species, level, synthesis| origin(species, level, synthesis, &[]);
    assert_eq!(judged(&rules, bare(GIFT, 8, 0))?, Ok(()));
    for refused in [
        bare(GIFT, 7, 0),
        bare(GIFT, 8, 1),
        bare(SPROUT, 40, 0),
        bare(MUTABLE, 40, 0),
    ] {
        let fault = Err(MemberFault::Groups);
        assert_eq!(judged(&rules, refused)?, fault, "{refused:?}");
    }
    let mut taught = bare(GIFT, 8, 0);
    taught.skill_groups[0].group = TAUGHT;
    assert_eq!(judged(&rules, taught)?, Ok(()));
    Ok(())
}

#[test]
fn a_changing_family_shares_its_entries_and_has_no_lower_stat_limit() -> TestResult {
    let bytes = Tables::synthetic().bytes();
    let rules = bytes.rules()?;
    for species in [MUTABLE, MUTATED] {
        let own = if species == MUTABLE { OWN } else { TAUGHT };
        for group in [INHERITED, own] {
            let grown = origin(species, 50, 0, &[(group, 0)]);
            assert_eq!(judged(&rules, grown)?, Ok(()), "{species} {group}");
            assert_eq!(weakest(&rules, grown)?, [1, 0, 0, 0, 0, 0]);
        }
        let foreign = origin(species, 50, 0, &[(RECRUITED, 0)]);
        assert_eq!(judged(&rules, foreign)?, Err(MemberFault::Origin));
        let young = origin(species, 4, 0, &[(own, 0)]);
        assert_eq!(judged(&rules, young)?, Err(MemberFault::Origin));
    }
    Ok(())
}

#[test]
fn a_recruit_starts_at_the_lowest_roll_and_grows_by_its_curves() -> TestResult {
    let bytes = Tables::synthetic().bytes();
    let rules = bytes.rules()?;
    let at = |level| origin(SPROUT, level, 0, &[(OWN, 0)]);
    assert_eq!(weakest(&rules, at(4))?, [36, 18, 27, 18, 18, 18]);
    assert_eq!(weakest(&rules, at(5))?, [37, 18, 27, 19, 19, 19]);
    assert_eq!(weakest(&rules, at(20))?, [62, 18, 51, 34, 34, 34]);
    let bred = origin(SPROUT, 20, 1, &[(OWN, 0)]);
    assert_eq!(weakest(&rules, bred)?, [30, 0, 30, 19, 19, 19]);
    Ok(())
}

#[test]
fn the_unrolled_stats_and_one_hit_point_bound_the_rolls() -> TestResult {
    let mut tables = Tables::synthetic();
    let mut starter = enemy(SPROUT, 4, [1, 20, 30, 20, 20, 20], [OWN, 0, 0]);
    starter.offsets = [0, 20, 1, 3, 0, 0];
    tables.enemies = vec![starter];
    let bytes = tables.bytes();
    let rules = bytes.rules()?;
    let recruit = origin(SPROUT, 4, 0, &[(OWN, 0)]);
    assert_eq!(weakest(&rules, recruit)?, [1, 20, 27, 20, 18, 18]);
    Ok(())
}

#[test]
fn growth_changes_curve_at_levels_ten_forty_and_fifty() -> TestResult {
    let bytes = Tables::synthetic().bytes();
    let rules = bytes.rules()?;
    let hp = |level| -> TestResult<u16> {
        Ok(weakest(&rules, origin(SPROUT, level, 10, &[(OWN, 0)]))?[0])
    };
    let reached = [1, 2, 10, 11, 40, 41, 50, 51, 99].map(hp);
    let expected = [1, 2, 10, 12, 70, 73, 100, 104, 296];
    for (reached, expected) in reached.into_iter().zip(expected) {
        assert_eq!(reached?, expected);
    }
    Ok(())
}

#[test]
fn a_gift_rolls_from_a_stat_capped_before_its_offset() -> TestResult {
    let mut tables = Tables::synthetic();
    tables.species[usize::from(GIFT)].ceilings = [999; 6];
    let gift = |hp, offset: i16| {
        let mut row = enemy(GIFT, 8, [hp, 20, 30, 20, 20, 20], [0; 3]);
        row.offsets[0] = offset;
        row
    };
    let mut lowest_hp = |hp, offset| -> TestResult<u16> {
        tables.enemies[5] = gift(hp, offset);
        let bytes = tables.bytes();
        let rules = bytes.rules()?;
        Ok(weakest(&rules, origin(GIFT, 8, 0, &[(OWN, 0)]))?[0])
    };
    assert_eq!(lowest_hp(2_000, 0)?, 899);
    assert_eq!(lowest_hp(2_000, -500)?, 449);
    assert_eq!(lowest_hp(2_000, -1_500)?, 149);
    assert_eq!(lowest_hp(2_000, -3_000)?, 290);
    assert_eq!(lowest_hp(999, -6_200)?, 229);
    Ok(())
}

#[test]
fn the_lowest_stats_never_pass_the_ceiling_of_the_species() -> TestResult {
    let mut tables = Tables::synthetic();
    tables.species[usize::from(SPROUT)].ceilings = [100, 15, 40, 20, 98, 99];
    let bytes = tables.bytes();
    let rules = bytes.rules()?;
    let bred = origin(SPROUT, 99, 10, &[(OWN, 0)]);
    assert_eq!(weakest(&rules, bred)?, [100, 0, 40, 20, 98, 98]);
    let recruit = origin(SPROUT, 50, 0, &[(OWN, 0)]);
    assert_eq!(weakest(&rules, recruit)?, [100, 15, 40, 20, 64, 64]);
    Ok(())
}
