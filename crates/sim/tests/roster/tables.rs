use playdqmj1_sim::{RosterError, RosterRules};

use crate::fixture::{OWN, SPROUT, Tables, TestResult, effect, skill};

fn refusal(tables: &Tables) -> TestResult<Option<RosterError>> {
    let bytes = tables.bytes();
    Ok(RosterRules::new(bytes.tables()?).err())
}

#[test]
fn species_outside_the_rules_are_reported_with_their_row() -> TestResult {
    let refused = Some(RosterError {
        table: "EnmyKindTbl",
        row: usize::from(SPROUT),
    });
    let mut tables = Tables::synthetic();
    assert_eq!(refusal(&tables)?, None);
    tables.species[usize::from(SPROUT)].curves[5][3] = 32;
    assert_eq!(refusal(&tables)?, refused);
    tables.species[usize::from(SPROUT)].curves[5][3] = 31;
    assert_eq!(refusal(&tables)?, None);
    tables.species[usize::from(SPROUT)].resistances[27] = 8;
    assert_eq!(refusal(&tables)?, refused);
    tables.species[usize::from(SPROUT)].resistances[27] = 7;
    tables.species[usize::from(SPROUT)].resistances[28] = 15;
    assert_eq!(refusal(&tables)?, None);
    tables.species[usize::from(SPROUT)].traits = [27, 28, 0, 0, 0];
    assert_eq!(refusal(&tables)?, refused);
    tables.species[usize::from(SPROUT)].traits = [27, 0, 28, 0, 0];
    assert_eq!(refusal(&tables)?, None);
    Ok(())
}

#[test]
fn tier_effects_and_skills_outside_the_rules_are_reported() -> TestResult {
    let refused = Some(RosterError {
        table: "SkillTbl",
        row: usize::from(OWN),
    });
    let mut tables = Tables::synthetic();
    let mut with_tier = |tier| {
        tables.groups[usize::from(OWN)].tiers[9] = tier;
        refusal(&tables)
    };
    for code in 0..=u8::MAX {
        let known = matches!(code, 0..=27 | 128..=214);
        let expected = if known { None } else { refused };
        assert_eq!(with_tier(effect(1, code))?, expected, "{code}");
    }
    assert_eq!(with_tier(skill(1, 255, [255, 0, 255]))?, None);
    assert_eq!(with_tier(skill(1, 256, [0; 3]))?, refused);
    assert_eq!(with_tier(skill(1, 1, [0, 0, 256]))?, refused);
    Ok(())
}

#[test]
fn refusals_name_the_table_and_the_row() {
    let error = RosterError {
        table: "SkillTbl",
        row: 7,
    };
    let text = "SkillTbl row 7 holds a value outside the game rules";
    assert_eq!(error.to_string(), text);
}
