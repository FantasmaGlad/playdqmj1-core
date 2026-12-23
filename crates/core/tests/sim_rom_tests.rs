use playdqmj1_core::formats::tables::ai::AiTables;
use playdqmj1_core::formats::tables::growth::{DamageItemTable, DamageTable};
use playdqmj1_core::formats::tables::item::ItemTable;
use playdqmj1_core::formats::tables::skill::TokugiTable;
use playdqmj1_core::nds::Rom;
use playdqmj1_core::sim::{
    ActionKind, AiMind, BattleLog, BattleMode, BattleOrder, BattlePrng, BattleRules, BattleState,
    ChangeSource, FighterSpec, Inventory, LogEvent, PrngState, SkillList, TeamSpec, Traits,
    choose_skill, resolve_turn, supports_ai_condition,
};

type Fault = Box<dyn std::error::Error>;

const ITEM_COUNT: u8 = 19;

fn read_eur_rom() -> Result<Vec<u8>, Fault> {
    let path = std::env::var_os("PLAYDQMJ1_ROM_EUR")
        .map(std::path::PathBuf::from)
        .ok_or("PLAYDQMJ1_ROM_EUR must hold the path of a EUR ROM")?;
    std::fs::read(&path)
        .map_err(|err| format!("PLAYDQMJ1_ROM_EUR {}: {err}", path.display()).into())
}

fn table<'a>(rom: &Rom<'a>, name: &str) -> Result<&'a [u8], Fault> {
    Ok(rom.nitrofs().file_by_path(name).ok_or(name)??)
}

fn parse_rules<'a>(rom: &Rom<'a>) -> Result<BattleRules<'a>, Fault> {
    Ok(BattleRules::new(
        DamageTable::parse(table(rom, "DamageTbl.bin")?)?,
        TokugiTable::parse(table(rom, "TokugiDataTbl.bin")?)?,
        &parse_minds(rom)?,
    )?
    .with_items(
        DamageItemTable::parse(table(rom, "DamageItemTbl.bin")?)?,
        ItemTable::parse(table(rom, "ItemTbl.bin")?)?,
    ))
}

fn parse_minds<'a>(rom: &Rom<'a>) -> Result<AiTables<'a>, Fault> {
    Ok(AiTables::parse(
        table(rom, "AI_ActionTBL.bin")?,
        table(rom, "AI_CorrectTbl.bin")?,
        table(rom, "AI_IntelTBL.bin")?,
        table(rom, "AI_PatternTbl.bin")?,
        table(rom, "AI_TargetSelectAllyTbl.bin")?,
        table(rom, "AI_TargetSelectEnemyTbl.bin")?,
        table(rom, "AI_TargetSelectItemTbl.bin")?,
    )?)
}

fn first_battle(prng: PrngState) -> Result<BattleState, Fault> {
    let hero = FighterSpec {
        species_id: 144,
        max_hp: 29,
        max_mp: 12,
        attack: 16,
        defense: 8,
        agility: 11,
        wisdom: 8,
        traits: Traits::from_bits(Traits::ACTS_FIRST).ok_or("trait")?,
        skills: SkillList::new(&[1, 235])?,
        ..FighterSpec::default()
    };
    let wild = FighterSpec {
        max_hp: 8,
        attack: 8,
        defense: 5,
        agility: 10,
        wisdom: 12,
        skills: SkillList::new(&[235])?,
        ..FighterSpec::default()
    };
    let team = |fighters| TeamSpec {
        fighters,
        items: Inventory::default(),
    };
    Ok(BattleState::start(
        BattleMode::Solo,
        BattlePrng::new(prng, PrngState::default()),
        [team(&[hero]), team(&[wild])],
    )?)
}

const fn order(actor: u8, target: u8, kind: ActionKind) -> BattleOrder {
    BattleOrder {
        actor,
        target,
        kind,
    }
}

const IDLE: ActionKind = ActionKind::Skill(235);

struct Recorded {
    start: PrngState,
    end: PrngState,
    orders: &'static [BattleOrder],
    target: u8,
    amount: u16,
    hp: u16,
}

const RECORDED: [Recorded; 3] = [
    Recorded {
        start: PrngState::new(0x4254, 0x765D_62A7),
        end: PrngState::new(0x425C, 0xB55C_5975),
        orders: &[order(0, 0, IDLE), order(4, 0, ActionKind::Attack)],
        target: 0,
        amount: 3,
        hp: 26,
    },
    Recorded {
        start: PrngState::new(0x42DA, 0xE104_F3FA),
        end: PrngState::new(0x42E2, 0xFECD_06D1),
        orders: &[order(0, 4, ActionKind::Attack), order(4, 4, IDLE)],
        target: 4,
        amount: 8,
        hp: 0,
    },
    Recorded {
        start: PrngState::new(0x40B6, 0x6DD4_0746),
        end: PrngState::new(0x40BE, 0xDA93_BAEA),
        orders: &[
            order(0, 0, ActionKind::Defend),
            order(4, 0, ActionKind::Attack),
        ],
        target: 0,
        amount: 1,
        hp: 28,
    },
];

#[test]
#[ignore = "requires a EUR ROM in PLAYDQMJ1_ROM_EUR"]
fn first_battle_blows_match_the_recorded_damage() -> Result<(), Fault> {
    let bytes = read_eur_rom()?;
    let rom = Rom::parse(&bytes)?;
    let rules = parse_rules(&rom)?;
    for recorded in RECORDED {
        let mut state = first_battle(recorded.start)?;
        let mut log = BattleLog::new();
        resolve_turn(&mut state, recorded.orders, &rules, &mut log)?;
        assert_eq!(state.prng().solo, recorded.end);
        assert!(log.as_slice().contains(&LogEvent::Damaged {
            target: recorded.target,
            amount: recorded.amount,
            source: ChangeSource::Action,
            critical: false,
        }));
        let view = state
            .monster_view(recorded.target)
            .ok_or("missing fighter")?;
        assert_eq!(view.hp, recorded.hp);
    }
    Ok(())
}

#[test]
#[ignore = "requires a EUR ROM in PLAYDQMJ1_ROM_EUR"]
fn every_skill_and_item_of_the_rom_is_supported() -> Result<(), Fault> {
    let bytes = read_eur_rom()?;
    let rom = Rom::parse(&bytes)?;
    let rules = parse_rules(&rom)?;
    for tokugi_id in 0..=u8::MAX {
        assert!(
            rules.supports(ActionKind::from_skill(tokugi_id)),
            "{tokugi_id}"
        );
    }
    for item_id in 0..ITEM_COUNT {
        assert!(rules.supports(ActionKind::Item(item_id)), "{item_id}");
    }
    Ok(())
}

#[test]
#[ignore = "requires a EUR ROM in PLAYDQMJ1_ROM_EUR"]
fn a_fighter_chooses_a_skill_from_the_rom_tables() -> Result<(), Fault> {
    let bytes = read_eur_rom()?;
    let rom = Rom::parse(&bytes)?;
    let rules = parse_rules(&rom)?;
    let minds = parse_minds(&rom)?;
    assert_eq!(minds.pattern_group_count(), 131);
    let mut state = first_battle(PrngState::new(0x40A2, 0x06B5_028A))?;
    let choice = choose_skill(&mut state, 0, AiMind::default(), &minds, &rules)?;
    let expected = order(0, 4, ActionKind::Skill(1));
    assert_eq!((choice.order, choice.score), (expected, Some(226)));
    let mut chosen = PrngState::new(0x4294, 0xB3E5_8EE0);
    chosen.next_u32();
    assert_eq!(state.prng().solo, chosen);
    let known = (0..320).filter(|&id| supports_ai_condition(id)).count();
    assert_eq!(known, 58);
    Ok(())
}
