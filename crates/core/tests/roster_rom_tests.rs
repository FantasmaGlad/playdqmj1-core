use playdqmj1_core::formats::tables::ai::AiTables;
use playdqmj1_core::formats::tables::growth::{AbilityCurveTable, DamageTable};
use playdqmj1_core::formats::tables::item::ItemTable;
use playdqmj1_core::formats::tables::monster::{
    BattleEnemy, BattleEnemyTable, MonsterSpecies, MonsterSpeciesTable,
};
use playdqmj1_core::formats::tables::skill::{SkillBonusTable, SkillSetTable, TokugiTable};
use playdqmj1_core::nds::Rom;
use playdqmj1_core::proto::{
    ClientMessage, Incoming, League, MAX_CLIENT_FRAME, QueueJoin, SEED_LEN, Team,
    decode_client_frame, encode_client_frame, seed_turn,
};
use playdqmj1_core::sim::{
    ActionKind, BattleLog, BattleMode, BattleOrder, BattlePrng, BattleRules, BattleState,
    FighterStats, Inventory, MemberFault, MonsterOrigin, RosterRules, RosterTables, SkillGroup,
    TeamMember, TeamRefusal, TeamSpec, Traits, resolve_turn,
};

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

const SHROUD: u8 = 69;
const PREPARED_REVIVAL: u8 = 182;

struct Case {
    fault: Option<MemberFault>,
    member: TeamMember,
    resistances: Vec<u8>,
    skills: Vec<u8>,
}

fn read_named_file(variable: &str) -> TestResult<Vec<u8>> {
    let path = std::env::var_os(variable)
        .map(std::path::PathBuf::from)
        .ok_or_else(|| format!("{variable} must hold the path of a file"))?;
    std::fs::read(&path).map_err(|err| format!("{variable} {}: {err}", path.display()).into())
}

fn roster_tables<'a>(rom: &Rom<'a>) -> TestResult<RosterTables<'a>> {
    let get = |name: &str| -> TestResult<&'a [u8]> {
        let file = rom.nitrofs().file_by_path(name);
        Ok(file.ok_or_else(|| format!("missing {name}"))??)
    };
    let bonuses = rom.profile().skill_bonuses.ok_or("unknown region")?;
    Ok(RosterTables {
        species: MonsterSpeciesTable::parse(get("EnmyKindTbl.bin")?)?,
        enemies: BattleEnemyTable::parse(get("BtlEnmyPrm.bin")?)?,
        growth: AbilityCurveTable::parse(get("AbilityTbl.bin")?)?,
        skill_sets: SkillSetTable::parse(get("SkillTbl.bin")?)?,
        bonuses: SkillBonusTable::parse(rom.arm9_table(bonuses)?)?,
        items: ItemTable::parse(get("ItemTbl.bin")?)?,
    })
}

fn battle_rules<'a>(rom: &Rom<'a>) -> TestResult<BattleRules<'a>> {
    let get = |name: &str| -> TestResult<&'a [u8]> {
        let file = rom.nitrofs().file_by_path(name);
        Ok(file.ok_or_else(|| format!("missing {name}"))??)
    };
    Ok(BattleRules::new(
        DamageTable::parse(get("DamageTbl.bin")?)?,
        TokugiTable::parse(get("TokugiDataTbl.bin")?)?,
        &AiTables::parse(
            get("AI_ActionTBL.bin")?,
            get("AI_CorrectTbl.bin")?,
            get("AI_IntelTBL.bin")?,
            get("AI_PatternTbl.bin")?,
            get("AI_TargetSelectAllyTbl.bin")?,
            get("AI_TargetSelectEnemyTbl.bin")?,
            get("AI_TargetSelectItemTbl.bin")?,
        )?,
    )?)
}

fn gift(
    rules: &RosterRules<'_>,
    species: &MonsterSpecies<'_>,
    enemy: &BattleEnemy<'_>,
    rate: u32,
) -> TestResult<TeamMember> {
    let ceilings = species.max_stats().to_array();
    let mut rolled = enemy.stats();
    for (at, stat) in rolled.iter_mut().enumerate() {
        let offset = enemy.stat_offsets()[at];
        let scaled = u32::from((*stat).min(999).wrapping_add_signed(offset)) * rate / 100;
        *stat = u16::try_from(scaled % 0x1_0000)?.min(ceilings[at]);
    }
    let origin = MonsterOrigin {
        species_id: enemy.species_id(),
        level: enemy.level(),
        synthesis: 0,
        skill_groups: enemy
            .skill_groups()
            .map(|group| SkillGroup { group, points: 0 }),
    };
    Ok(TeamMember {
        origin,
        weapon: 0,
        traits: rules.traits(&origin)?,
        stats: FighterStats::from_array(rolled),
    })
}

fn fault_named(name: &str) -> TestResult<Option<MemberFault>> {
    Ok(match name {
        "ok" => None,
        "species" => Some(MemberFault::Species),
        "synthesis" => Some(MemberFault::Synthesis),
        "level" => Some(MemberFault::Level),
        "groups" => Some(MemberFault::Groups),
        "points" => Some(MemberFault::Points),
        "origin" => Some(MemberFault::Origin),
        "traits" => Some(MemberFault::Traits),
        "weapon" => Some(MemberFault::Weapon),
        "stats" => Some(MemberFault::Stats),
        other => return Err(format!("unknown verdict {other}").into()),
    })
}

fn numbers<T: std::str::FromStr<Err: std::error::Error + 'static>>(
    list: &str,
) -> TestResult<Vec<T>> {
    Ok(list.split(',').map(str::parse).collect::<Result<_, _>>()?)
}

fn skill_group(text: &str) -> TestResult<SkillGroup> {
    let (group, points) = text.split_once(':').ok_or("group:points")?;
    Ok(SkillGroup {
        group: group.parse()?,
        points: points.parse()?,
    })
}

fn parse_case(line: &str) -> TestResult<Case> {
    let fields: Vec<&str> = line.split(' ').collect();
    let &[
        verdict,
        species,
        level,
        synthesis,
        groups,
        weapon,
        traits,
        stats,
        tiers,
        skills,
    ] = fields.as_slice()
    else {
        return Err(format!("ten fields expected: {line}").into());
    };
    let mut origin = MonsterOrigin {
        species_id: species.parse()?,
        level: level.parse()?,
        synthesis: synthesis.parse()?,
        ..MonsterOrigin::default()
    };
    for (slot, text) in origin.skill_groups.iter_mut().zip(groups.split(',')) {
        *slot = skill_group(text)?;
    }
    let stats: [u16; 6] = numbers(stats)?.try_into().map_err(|_| "six stats")?;
    let known = skills != "-";
    Ok(Case {
        fault: fault_named(verdict)?,
        member: TeamMember {
            origin,
            weapon: weapon.parse()?,
            traits: Traits::from_bits(u32::from_str_radix(traits, 16)?).ok_or("traits")?,
            stats: FighterStats::from_array(stats),
        },
        resistances: tiers
            .chars()
            .filter_map(|c| c.to_digit(16)?.try_into().ok())
            .collect(),
        skills: if known { numbers(skills)? } else { Vec::new() },
    })
}

fn check_accepted(rules: &RosterRules<'_>, team: &[&Case]) -> TestResult {
    let members: Vec<TeamMember> = team.iter().map(|case| case.member).collect();
    let league = League::Vanilla;
    let sent = Team::new(&members, Inventory::default())?;
    let message = ClientMessage::QueueJoin(QueueJoin { league, team: sent });
    let mut frame = [0; MAX_CLIENT_FRAME];
    let len = encode_client_frame(&message, &mut frame)?;
    assert_eq!(
        decode_client_frame(&frame[..len])?,
        Incoming::Message(message)
    );
    assert_eq!(
        rules.judge(sent.members(), sent.items()),
        Ok(()),
        "{members:?}"
    );
    let mut fighters = Vec::new();
    for case in team {
        let fighter = rules.fighter(&case.member)?;
        assert_eq!(fighter.resistances, *case.resistances, "{:?}", case.member);
        assert_eq!(fighter.skills.as_slice(), case.skills, "{:?}", case.member);
        fighters.push(fighter);
    }
    let side = TeamSpec {
        fighters: &fighters,
        items: *sent.items(),
    };
    BattleState::start(BattleMode::WifiSynced, BattlePrng::default(), [side, side])?;
    Ok(())
}

#[test]
#[ignore = "requires a EUR ROM in PLAYDQMJ1_ROM_EUR and cases in PLAYDQMJ1_TEAM_CASES"]
fn monsters_built_by_the_game_are_accepted_and_forged_ones_refused() -> TestResult {
    let bytes = read_named_file("PLAYDQMJ1_ROM_EUR")?;
    let rom = Rom::parse(&bytes)?;
    let rules = RosterRules::new(roster_tables(&rom)?)?;
    let text = String::from_utf8(read_named_file("PLAYDQMJ1_TEAM_CASES")?)?;
    let cases = text
        .lines()
        .map(parse_case)
        .collect::<TestResult<Vec<_>>>()?;
    let (accepted, forged): (Vec<_>, Vec<_>) = cases.iter().partition(|case| case.fault.is_none());
    for team in accepted.chunks(3) {
        check_accepted(&rules, team)?;
    }
    let mut seen = std::collections::HashSet::new();
    for (count, case) in forged.iter().enumerate() {
        let index = count % 3;
        let mut team = [accepted[count % accepted.len()].member; 3];
        team[index] = case.member;
        let fault = case.fault.ok_or("forged")?;
        let index = u8::try_from(index)?;
        assert_eq!(
            rules.judge(&team, &Inventory::default()),
            Err(TeamRefusal::Member { index, fault }),
            "{:?}",
            case.member
        );
        seen.insert(fault);
    }
    assert!(accepted.len() > 3_000);
    assert_eq!(seen.len(), 9);
    Ok(())
}

fn owner(accepted: &[&Case], skill: u8) -> TestResult<TeamMember> {
    let owners = accepted.iter().filter(|case| case.skills.contains(&skill));
    let best = owners.max_by_key(|case| (case.member.stats.max_hp, case.member.stats.max_mp));
    Ok(best.ok_or("no owner")?.member)
}

#[test]
#[ignore = "requires a EUR ROM in PLAYDQMJ1_ROM_EUR and cases in PLAYDQMJ1_TEAM_CASES"]
fn a_legal_team_cannot_block_a_turn_with_a_shrouded_release() -> TestResult {
    let bytes = read_named_file("PLAYDQMJ1_ROM_EUR")?;
    let rom = Rom::parse(&bytes)?;
    let (roster, rules) = (RosterRules::new(roster_tables(&rom)?)?, battle_rules(&rom)?);
    let text = String::from_utf8(read_named_file("PLAYDQMJ1_TEAM_CASES")?)?;
    let cases = text
        .lines()
        .map(parse_case)
        .collect::<TestResult<Vec<_>>>()?;
    let accepted: Vec<&Case> = cases.iter().filter(|case| case.fault.is_none()).collect();
    let team = [
        owner(&accepted, SHROUD)?,
        owner(&accepted, PREPARED_REVIVAL)?,
    ];
    assert_eq!(roster.judge(&team, &Inventory::default()), Ok(()));
    let fighters = [roster.fighter(&team[0])?, roster.fighter(&team[1])?];
    let side = TeamSpec {
        fighters: &fighters,
        items: Inventory::default(),
    };
    let order = |actor, target, kind| BattleOrder {
        actor,
        target,
        kind,
    };
    let rest = [4, 5].map(|slot| order(slot, slot, ActionKind::Defend));
    let turns = [
        [
            order(0, 0, ActionKind::Defend),
            order(1, 1, ActionKind::Skill(PREPARED_REVIVAL)),
        ],
        [
            order(0, 0, ActionKind::Skill(SHROUD)),
            order(1, 4, ActionKind::Attack),
        ],
    ];
    for seed in 0..1_000 {
        let mut state =
            BattleState::start(BattleMode::WifiSynced, BattlePrng::default(), [side; 2])?;
        for own in turns {
            seed_turn(&mut state, seed, &[3; SEED_LEN]);
            let orders = [own, rest].concat();
            resolve_turn(&mut state, &orders, &rules, &mut BattleLog::new())?;
        }
        assert_eq!(state.turn(), 2);
    }
    Ok(())
}

#[test]
#[ignore = "requires a EUR ROM in PLAYDQMJ1_ROM_EUR"]
fn every_monster_the_game_can_give_is_accepted_at_every_roll() -> TestResult {
    let bytes = read_named_file("PLAYDQMJ1_ROM_EUR")?;
    let rom = Rom::parse(&bytes)?;
    let tables = roster_tables(&rom)?;
    let rules = RosterRules::new(tables)?;
    let mut given = 0;
    for enemy in tables.enemies.iter() {
        let species = tables.species.get(usize::from(enemy.species_id()));
        let Some(species) = species.filter(|species| species.library_number() != 0) else {
            continue;
        };
        for rate in 90..110 {
            let member = gift(&rules, &species, &enemy, rate)?;
            let verdict = rules.judge(&[member], &Inventory::default());
            assert_eq!(verdict, Ok(()), "{rate} {member:?}");
            assert!(rules.fighter(&member).is_ok());
            given += 1;
        }
    }
    assert_eq!(given, 818 * 20);
    Ok(())
}

#[test]
#[ignore = "requires a EUR ROM in PLAYDQMJ1_ROM_EUR"]
fn seven_traits_can_outlive_the_skill_group_that_gave_them() -> TestResult {
    let bytes = read_named_file("PLAYDQMJ1_ROM_EUR")?;
    let rom = Rom::parse(&bytes)?;
    let tables = roster_tables(&rom)?;
    let rules = RosterRules::new(tables)?;
    let species = tables.species.get(1).ok_or("species 1")?;
    let mut origin = MonsterOrigin {
        species_id: 1,
        level: 1,
        synthesis: 1,
        ..MonsterOrigin::default()
    };
    origin.skill_groups[0].group = species.skill_group();
    let innate = rules.traits(&origin)?.bits();
    let [_, stats] = rules.stat_range(&origin, 0)?;
    let is_kept = |number: &u8| {
        let bits = innate | Traits::bit(*number);
        let member = TeamMember {
            origin,
            weapon: 0,
            traits: Traits::from_bits(bits).unwrap_or_default(),
            stats,
        };
        bits != innate && rules.judge(&[member], &Inventory::default()).is_ok()
    };
    let kept: Vec<u8> = (1..=Traits::COUNT).filter(is_kept).collect();
    assert_eq!(kept, [6, 14, 15, 24, 25, 26, 27]);
    Ok(())
}
