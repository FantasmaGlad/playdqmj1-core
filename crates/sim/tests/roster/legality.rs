use playdqmj1_sim::{
    FighterStats, Inventory, ItemStack, MemberFault, MonsterOrigin, RosterRules, SkillGroup,
    TeamMember, TeamRefusal, Traits,
};

use crate::fixture::{
    ELDER, HERB, HOLLOW, HUNTER, INHERITED, INNATE, MASTER, MISER, OWN, RECRUITED, SAVER, SCRIPTED,
    SPROUT, STAFF, SWORD, TAUGHT, Tables, TestResult, UNDEFINED, WARDS, WHIP, enemy, origin,
    strongest, verdict, with_stat,
};

fn bred(rules: &RosterRules<'_>, groups: &[(u8, u8)]) -> TestResult<TeamMember> {
    strongest(rules, origin(SPROUT, 30, 3, groups))
}

fn with_traits(member: TeamMember, bits: u32) -> TestResult<TeamMember> {
    let traits = Traits::from_bits(bits).ok_or("known traits")?;
    Ok(TeamMember { traits, ..member })
}

#[test]
fn a_team_holds_one_to_three_monsters_and_no_item() -> TestResult {
    let bytes = Tables::synthetic().bytes();
    let rules = bytes.rules()?;
    let member = bred(&rules, &[(OWN, 0)])?;
    let none = Inventory::default();
    for count in 0..=5 {
        let expected = match count {
            1..=3 => Ok(()),
            _ => Err(TeamRefusal::Size { count }),
        };
        assert_eq!(rules.judge(&vec![member; count], &none), expected);
    }
    let item_id = HERB;
    let stock = Inventory::new(&[ItemStack { item_id, count: 1 }])?;
    assert_eq!(rules.judge(&[member], &stock), Err(TeamRefusal::Items));
    Ok(())
}

#[test]
fn a_refusal_names_the_first_faulty_member() -> TestResult {
    let bytes = Tables::synthetic().bytes();
    let rules = bytes.rules()?;
    let member = bred(&rules, &[(OWN, 0)])?;
    let forged = TeamMember {
        weapon: WHIP,
        ..member
    };
    let judge = |team: &[TeamMember]| rules.judge(team, &Inventory::default());
    let refusal = |index| {
        let fault = MemberFault::Weapon;
        Err(TeamRefusal::Member { index, fault })
    };
    assert_eq!(judge(&[member, member, forged]), refusal(2));
    assert_eq!(judge(&[member, forged, forged]), refusal(1));
    assert_eq!(judge(&[forged, member, member]), refusal(0));
    Ok(())
}

#[test]
fn species_synthesis_and_level_have_their_own_limits() -> TestResult {
    let bytes = Tables::synthetic().bytes();
    let rules = bytes.rules()?;
    let member = bred(&rules, &[(OWN, 0)])?;
    let faults = [
        (0, 30, 3, MemberFault::Species),
        (SCRIPTED, 30, 3, MemberFault::Species),
        (HOLLOW, 30, 3, MemberFault::Species),
        (8, 30, 3, MemberFault::Species),
        (u16::MAX, 30, 3, MemberFault::Species),
        (SPROUT, 30, 100, MemberFault::Synthesis),
        (SPROUT, 30, u8::MAX, MemberFault::Synthesis),
        (SPROUT, 0, 3, MemberFault::Level),
        (SPROUT, 51, 0, MemberFault::Level),
        (SPROUT, 51, 4, MemberFault::Level),
        (SPROUT, 76, 5, MemberFault::Level),
        (SPROUT, 76, 9, MemberFault::Level),
        (SPROUT, 100, 10, MemberFault::Level),
    ];
    for (species_id, level, synthesis, fault) in faults {
        let origin = MonsterOrigin {
            species_id,
            level,
            synthesis,
            ..member.origin
        };
        let forged = TeamMember { origin, ..member };
        assert_eq!(verdict(&rules, &forged), Err(fault), "{origin:?}");
    }
    for (level, synthesis) in [(50, 0), (50, 4), (75, 5), (75, 9), (99, 10), (99, 99)] {
        let legal = strongest(&rules, origin(SPROUT, level, synthesis, &[(OWN, 0)]))?;
        assert_eq!(verdict(&rules, &legal), Ok(()), "{level} {synthesis}");
    }
    Ok(())
}

#[test]
fn skill_groups_are_defined_distinct_and_packed() -> TestResult {
    let bytes = Tables::synthetic().bytes();
    let rules = bytes.rules()?;
    let member = bred(&rules, &[(OWN, 0), (TAUGHT, 0), (RECRUITED, 0)])?;
    assert_eq!(verdict(&rules, &member), Ok(()));
    for groups in [
        [0, 0, 0],
        [0, OWN, 0],
        [OWN, 0, TAUGHT],
        [OWN, OWN, 0],
        [OWN, TAUGHT, OWN],
        [OWN, TAUGHT, TAUGHT],
        [OWN, UNDEFINED, 0],
        [8, 0, 0],
        [u8::MAX, 0, 0],
    ] {
        let mut forged = member;
        forged.origin.skill_groups = groups.map(|group| SkillGroup { group, points: 0 });
        assert_eq!(
            verdict(&rules, &forged),
            Err(MemberFault::Groups),
            "{groups:?}"
        );
    }
    Ok(())
}

#[test]
fn points_stop_at_the_maximum_of_their_group() -> TestResult {
    let bytes = Tables::synthetic().bytes();
    let rules = bytes.rules()?;
    let member = bred(&rules, &[(OWN, 100), (ELDER, 75)])?;
    assert_eq!(verdict(&rules, &member), Ok(()));
    for (slot, points) in [(0, 101), (1, 76), (2, 1)] {
        let mut forged = member;
        forged.origin.skill_groups[slot].points = points;
        assert_eq!(verdict(&rules, &forged), Err(MemberFault::Points), "{slot}");
    }
    Ok(())
}

#[test]
fn a_bred_monster_may_keep_granted_traits_and_nothing_else() -> TestResult {
    let bytes = Tables::synthetic().bytes();
    let rules = bytes.rules()?;
    let plain = bred(&rules, &[(OWN, 0)])?;
    let saver = bred(&rules, &[(TAUGHT, 10)])?;
    let miser = bred(&rules, &[(RECRUITED, 50)])?;
    let accepted = [
        (plain, INNATE),
        (plain, INNATE | HUNTER),
        (plain, INNATE | HUNTER | MISER | MASTER),
        (plain, INNATE | SAVER),
        (saver, INNATE | SAVER),
        (saver, INNATE | MISER),
        (saver, INNATE | MISER | HUNTER),
        (miser, INNATE | MISER),
    ];
    for (member, bits) in accepted {
        let member = with_traits(member, bits)?;
        assert_eq!(verdict(&rules, &member), Ok(()), "{bits:#x}");
    }
    let refused = [
        (plain, 0),
        (plain, HUNTER),
        (plain, INNATE | 1),
        (plain, INNATE | HUNTER | 1 << 4),
        (plain, INNATE | SAVER | MISER),
        (saver, INNATE),
        (saver, INNATE | HUNTER),
        (saver, SAVER),
        (saver, INNATE | SAVER | MISER),
        (miser, INNATE | SAVER | MISER),
        (miser, INNATE | SAVER),
    ];
    for (member, bits) in refused {
        let forged = with_traits(member, bits)?;
        assert_eq!(
            verdict(&rules, &forged),
            Err(MemberFault::Traits),
            "{bits:#x}"
        );
    }
    Ok(())
}

#[test]
fn a_recruit_has_exactly_the_traits_of_its_groups() -> TestResult {
    let bytes = Tables::synthetic().bytes();
    let rules = bytes.rules()?;
    let recruit = strongest(&rules, origin(SPROUT, 30, 0, &[(TAUGHT, 10)]))?;
    assert_eq!(verdict(&rules, &recruit), Ok(()));
    for bits in [INNATE, INNATE | SAVER | HUNTER, INNATE | MISER, SAVER] {
        let forged = with_traits(recruit, bits)?;
        assert_eq!(
            verdict(&rules, &forged),
            Err(MemberFault::Traits),
            "{bits:#x}"
        );
    }
    Ok(())
}

#[test]
fn a_weapon_suits_the_species_or_the_trait_that_masters_all() -> TestResult {
    let bytes = Tables::synthetic().bytes();
    let rules = bytes.rules()?;
    let armed = |groups: &[(u8, u8)], bits: u32, weapon: u8| -> TestResult<_> {
        let plain = with_traits(bred(&rules, groups)?, bits)?;
        let stats = rules
            .stat_range(&plain.origin, weapon)
            .map(|[_, high]| high);
        let stats = stats.unwrap_or(plain.stats);
        let member = TeamMember {
            weapon,
            stats,
            ..plain
        };
        Ok(verdict(&rules, &member))
    };
    let own = [(OWN, 0)];
    for weapon in [0, SWORD, STAFF] {
        assert_eq!(armed(&own, INNATE, weapon)?, Ok(()), "{weapon}");
    }
    for weapon in [HERB, TAUGHT, WHIP, 6, u8::MAX] {
        assert_eq!(
            armed(&own, INNATE, weapon)?,
            Err(MemberFault::Weapon),
            "{weapon}"
        );
    }
    assert_eq!(armed(&own, INNATE | MASTER, WHIP)?, Ok(()));
    let master = [(INHERITED, 100)];
    assert_eq!(armed(&master, INNATE | HUNTER | MASTER, WHIP)?, Ok(()));
    assert_eq!(
        armed(&master, INNATE | HUNTER | MASTER, HERB)?,
        Err(MemberFault::Weapon)
    );
    Ok(())
}

#[test]
fn each_stat_stays_between_the_weakest_and_the_strongest_monster() -> TestResult {
    let bytes = Tables::synthetic().bytes();
    let rules = bytes.rules()?;
    let origin = origin(SPROUT, 30, 3, &[(OWN, 30), (WARDS, 0)]);
    let [low, high] = rules
        .stat_range(&origin, STAFF)?
        .map(FighterStats::to_array);
    assert_eq!(low, [108, 6, 45, 29, 29, 31]);
    assert_eq!(high, [358, 206, 252, 220, 180, 162]);
    let strongest = strongest(&rules, origin)?;
    for at in 0..6 {
        let member = |value| TeamMember {
            weapon: STAFF,
            stats: with_stat(FighterStats::from_array(high), at, value),
            ..strongest
        };
        for legal in [low[at], high[at]] {
            assert_eq!(verdict(&rules, &member(legal)), Ok(()), "{at}");
        }
        for forged in [low[at] - 1, high[at] + 1] {
            let refused = Err(MemberFault::Stats);
            assert_eq!(verdict(&rules, &member(forged)), refused, "{at}");
        }
    }
    Ok(())
}

#[test]
fn no_bonus_lifts_a_stat_above_the_limit_of_the_game() -> TestResult {
    let mut tables = Tables::synthetic();
    tables.species[usize::from(SPROUT)].ceilings = [998, 2_000, 995, 999, 0, 999];
    let bytes = tables.bytes();
    let rules = bytes.rules()?;
    let bred = origin(SPROUT, 1, 1, &[(OWN, 30)]);
    let [_, high] = rules.stat_range(&bred, SWORD)?;
    assert_eq!(high.to_array(), [999, 999, 999, 999, 0, 999]);

    tables.species[usize::from(SPROUT)].ceilings = [u16::MAX; 6];
    tables.enemies = vec![enemy(SPROUT, 1, [u16::MAX; 6], [OWN, 0, 0])];
    let bytes = tables.bytes();
    let rules = bytes.rules()?;
    let grown = origin(SPROUT, 50, 0, &[(OWN, 30)]);
    let limit = FighterStats::from_array([999; 6]);
    assert_eq!(rules.stat_range(&grown, SWORD)?[1], limit);
    Ok(())
}
