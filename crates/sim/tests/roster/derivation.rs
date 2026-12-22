use playdqmj1_sim::{
    BattleMode, BattlePrng, BattleState, FighterStats, Inventory, MemberFault, MonsterOrigin,
    RosterRules, TeamMember, TeamSpec, Traits,
};

use crate::fixture::{
    ELDER, INHERITED, INNATE, MISER, OWN, RECRUITED, SAVER, SCRIPTED, SPROUT, SWORD, TAUGHT,
    Tables, TestResult, WARDS, origin, strongest, with_stat,
};

fn bred(groups: &[(u8, u8)]) -> MonsterOrigin {
    origin(SPROUT, 1, 1, groups)
}

fn skills(rules: &RosterRules<'_>, groups: &[(u8, u8)]) -> TestResult<Vec<u8>> {
    let fighter = rules.fighter(&strongest(rules, bred(groups))?)?;
    Ok(fighter.skills.as_slice().to_vec())
}

fn highest(rules: &RosterRules<'_>, groups: &[(u8, u8)]) -> TestResult<[u16; 6]> {
    let [_, high] = rules.stat_range(&bred(groups), 0)?;
    Ok(high.to_array())
}

#[test]
fn points_unlock_every_tier_up_to_the_last_cost_they_reach() -> TestResult {
    let bytes = Tables::synthetic().bytes();
    let rules = bytes.rules()?;
    assert_eq!(skills(&rules, &[(OWN, 2)])?, []);
    assert_eq!(skills(&rules, &[(OWN, 3)])?, [10]);
    assert_eq!(skills(&rules, &[(OWN, 9)])?, [10]);
    assert_eq!(skills(&rules, &[(OWN, 10)])?, [11]);
    let ceilings = [300, 200, 250, 220, 180, 160];
    assert_eq!(highest(&rules, &[(OWN, 19)])?, ceilings);
    assert_eq!(
        highest(&rules, &[(OWN, 20)])?,
        [350, 200, 250, 220, 180, 160]
    );
    assert_eq!(
        highest(&rules, &[(OWN, 30)])?,
        [350, 200, 252, 220, 180, 160]
    );
    let tier = |points| -> TestResult<u8> {
        Ok(rules
            .fighter(&strongest(&rules, bred(&[(OWN, points)]))?)?
            .resistances[4])
    };
    assert_eq!((tier(39)?, tier(40)?), (1, 2));
    Ok(())
}

#[test]
fn a_tier_out_of_cost_order_is_unlocked_by_the_next_one() -> TestResult {
    let mut tables = Tables::synthetic();
    tables.groups[usize::from(OWN)].tiers[0].cost = 90;
    let bytes = tables.bytes();
    let rules = bytes.rules()?;
    assert_eq!(skills(&rules, &[(OWN, 9)])?, []);
    assert_eq!(skills(&rules, &[(OWN, 10)])?, [11]);
    Ok(())
}

#[test]
fn a_tier_can_teach_a_skill_and_apply_an_effect() -> TestResult {
    let mut tables = Tables::synthetic();
    tables.groups[usize::from(OWN)].tiers[0].effect = 131;
    let bytes = tables.bytes();
    let rules = bytes.rules()?;
    assert_eq!(skills(&rules, &[(OWN, 3)])?, [10]);
    assert_eq!(highest(&rules, &[(OWN, 3)])?[0], 350);
    Ok(())
}

#[test]
fn a_species_has_all_its_innate_traits() -> TestResult {
    let mut tables = Tables::synthetic();
    tables.species[usize::from(SPROUT)].traits = [3, 9, 1, 0, 6];
    let bytes = tables.bytes();
    let traits = bytes.rules()?.traits(&bred(&[(OWN, 0)]))?;
    assert_eq!(traits.bits(), INNATE | 1 << 8 | 1);
    Ok(())
}

#[test]
fn a_replaced_skill_stays_hidden_in_any_group_order() -> TestResult {
    let bytes = Tables::synthetic().bytes();
    let rules = bytes.rules()?;
    assert_eq!(skills(&rules, &[(TAUGHT, 20)])?, [10]);
    assert_eq!(skills(&rules, &[(TAUGHT, 20), (OWN, 3)])?, [10]);
    assert_eq!(
        skills(&rules, &[(TAUGHT, 20), (OWN, 10), (RECRUITED, 5)])?,
        [11, 20]
    );
    assert_eq!(
        skills(&rules, &[(RECRUITED, 5), (OWN, 10), (TAUGHT, 20)])?,
        [11, 20]
    );
    Ok(())
}

#[test]
fn bonuses_of_every_group_and_of_the_weapon_add_up() -> TestResult {
    let bytes = Tables::synthetic().bytes();
    let rules = bytes.rules()?;
    let groups = [(OWN, 30), (ELDER, 75)];
    assert_eq!(highest(&rules, &groups)?, [390, 200, 252, 220, 180, 161]);
    let [_, armed] = rules.stat_range(&bred(&groups), SWORD)?;
    assert_eq!(armed.to_array(), [390, 200, 259, 220, 180, 161]);
    Ok(())
}

#[test]
fn resistance_effects_stop_at_tier_five_and_leave_stronger_tiers() -> TestResult {
    let bytes = Tables::synthetic().bytes();
    let rules = bytes.rules()?;
    let member = strongest(&rules, bred(&[(OWN, 40), (WARDS, 1)]))?;
    let mut expected = [1; 28];
    expected[..5].copy_from_slice(&[0, 1, 5, 7, 5]);
    assert_eq!(rules.fighter(&member)?.resistances, expected);
    Ok(())
}

#[test]
fn the_stronger_saving_trait_hides_the_weaker_one() -> TestResult {
    let bytes = Tables::synthetic().bytes();
    let rules = bytes.rules()?;
    let traits = |groups: &[(u8, u8)]| rules.traits(&bred(groups)).map(Traits::bits);
    assert_eq!(traits(&[(OWN, 100)]), Ok(INNATE));
    assert_eq!(traits(&[(TAUGHT, 9)]), Ok(INNATE));
    assert_eq!(traits(&[(TAUGHT, 10)]), Ok(INNATE | SAVER));
    assert_eq!(traits(&[(RECRUITED, 50)]), Ok(INNATE | MISER));
    for groups in [
        [(TAUGHT, 10), (RECRUITED, 50)],
        [(RECRUITED, 50), (TAUGHT, 10)],
    ] {
        assert_eq!(traits(&groups), Ok(INNATE | MISER));
    }
    Ok(())
}

#[test]
fn a_fighter_keeps_what_the_member_declares_and_can_start_a_battle() -> TestResult {
    let bytes = Tables::synthetic().bytes();
    let rules = bytes.rules()?;
    let member = TeamMember {
        origin: origin(SCRIPTED, 99, 200, &[(INHERITED, 100), (OWN, 10)]),
        weapon: 200,
        traits: Traits::from_bits(Traits::KNOWN).ok_or("known traits")?,
        stats: FighterStats::from_array([9_999, 9_999, 999, 0, 1, 2]),
    };
    let fighter = rules.fighter(&member)?;
    assert_eq!((fighter.species_id, fighter.family), (SCRIPTED, 1));
    assert_eq!((fighter.level, fighter.weapon), (99, 200));
    assert_eq!(fighter.traits, member.traits);
    assert_eq!((fighter.max_hp, fighter.max_mp), (9_999, 9_999));
    assert_eq!((fighter.attack, fighter.defense), (999, 0));
    assert_eq!((fighter.agility, fighter.wisdom), (1, 2));
    assert_eq!(fighter.skills.as_slice(), [11]);
    let side = TeamSpec {
        fighters: &[fighter],
        items: Inventory::default(),
    };
    BattleState::start(BattleMode::Arena, BattlePrng::default(), [side, side])?;
    Ok(())
}

#[test]
fn a_fighter_needs_known_rows_and_stats_the_engine_accepts() -> TestResult {
    let bytes = Tables::synthetic().bytes();
    let rules = bytes.rules()?;
    let valid = strongest(&rules, bred(&[(OWN, 0)]))?;
    let with_origin = |origin| TeamMember { origin, ..valid };
    let with_stats = |at, value| TeamMember {
        stats: with_stat(valid.stats, at, value),
        ..valid
    };
    let cases = [
        (
            with_origin(origin(0, 1, 1, &[(OWN, 0)])),
            MemberFault::Species,
        ),
        (
            with_origin(origin(8, 1, 1, &[(OWN, 0)])),
            MemberFault::Species,
        ),
        (
            with_origin(origin(SPROUT, 0, 1, &[(OWN, 0)])),
            MemberFault::Level,
        ),
        (
            with_origin(origin(SPROUT, 100, 1, &[(OWN, 0)])),
            MemberFault::Level,
        ),
        (with_origin(bred(&[(8, 0)])), MemberFault::Groups),
        (with_stats(0, 0), MemberFault::Stats),
        (with_stats(0, 10_000), MemberFault::Stats),
        (with_stats(1, 10_000), MemberFault::Stats),
        (with_stats(2, 1_000), MemberFault::Stats),
        (with_stats(5, 1_000), MemberFault::Stats),
    ];
    for (member, fault) in cases {
        assert_eq!(rules.fighter(&member), Err(fault), "{member:?}");
    }
    assert!(rules.fighter(&valid).is_ok());
    Ok(())
}
