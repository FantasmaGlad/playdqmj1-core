mod fixture;

use fixture::{Tables, unit};
use playdqmj1_sim::{
    BattleMode, BattlePrng, PrngState, ResistanceOutcome, SCOUT_MAX_BP,
    damage::{apply_resistance_and_guard, eval_critical_base, eval_physical_base},
    eval_scout_contribution_bp,
};

const MAX_STAT_VALUE: u16 = 9_999;
const DAMAGE_CAP: i16 = 9_999;

fn prng() -> BattlePrng {
    let seed = PrngState::new(7, 0x1234_5678);
    BattlePrng::new(seed, seed)
}

#[test]
fn physical_damage_reaches_the_cap_at_the_highest_stats() -> Result<(), String> {
    let tables = Tables::synthetic();
    let rules = tables.rules()?;
    let attack = rules.tokugi_profile(0).map_err(|e| format!("{e}"))?;
    let defender = unit(1, MAX_STAT_VALUE, 1, 1, 1);
    let mut previous = 0;
    for value in [500, 2_000, 6_000, MAX_STAT_VALUE] {
        let mut attacker = unit(0, 100, value, 1, 1);
        attacker.tension_stage = 4;
        let mode = BattleMode::WifiSynced;
        let damage = eval_physical_base(&attacker, &defender, &attack, mode, 0, &mut prng());
        assert!(damage >= previous, "attack {value} deals {damage}");
        previous = damage;
    }
    assert_eq!(previous, DAMAGE_CAP);
    Ok(())
}

#[test]
fn boosted_critical_and_weakness_do_not_wrap() -> Result<(), String> {
    let tables = Tables::synthetic();
    let rules = tables.rules()?;
    let attack = rules.tokugi_profile(0).map_err(|e| format!("{e}"))?;
    let mode = BattleMode::WifiSynced;
    let mut attacker = unit(0, 100, MAX_STAT_VALUE, 1, 1);
    attacker.stat_stages.attack = 2;
    attacker.tension_stage = 4;
    let mut defender = unit(1, MAX_STAT_VALUE, 1, 1, 1);
    let critical = eval_critical_base(&attacker, &defender, &attack, mode, 0, 4, &mut prng());
    assert!(critical > DAMAGE_CAP, "critical deals {critical}");

    let mut weakness = attack;
    weakness.resist_category_primary = 8;
    defender.resistances = [0; 20];
    let resisted = apply_resistance_and_guard(critical, &defender, &weakness, mode, 4, 0);
    assert_eq!(resisted, ResistanceOutcome::Damage(i16::MAX));
    Ok(())
}

#[test]
fn scouting_contribution_stays_exact_at_the_highest_damage() {
    let attacker = unit(0, 100, MAX_STAT_VALUE, 1, 1);
    let mut target = unit(1, MAX_STAT_VALUE, 1, 1, 1);
    target.hp = 1;
    target.initial_hp = 1;
    target.scout_rate = 254;
    let contribution =
        |damage, owned| eval_scout_contribution_bp(damage, &attacker, &target, owned);
    assert_eq!(contribution(DAMAGE_CAP, 0), SCOUT_MAX_BP);
    assert_eq!(contribution(i16::MAX, 0), SCOUT_MAX_BP);
    assert_eq!(contribution(DAMAGE_CAP, u16::MAX), 343);
}
