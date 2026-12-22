use playdqmj1_formats::tables::growth::{ABILITY_TABLE_LEN, AbilityCurveTable, LEVELS_COUNT};
use playdqmj1_formats::tables::item::{ITEM_MAGIC, ItemTable};
use playdqmj1_formats::tables::monster::{
    BTL_ENMY_MAGIC, BattleEnemyTable, ENMY_KIND_MAGIC, MonsterSpeciesTable,
};
use playdqmj1_formats::tables::skill::{
    SKILL_BONUS_LEN, SKILL_MAGIC, SkillBonusTable, SkillSetTable,
};
use playdqmj1_sim::{
    FighterStats, Inventory, MemberFault, MonsterOrigin, RosterRules, RosterTables, SkillGroup,
    TeamMember, TeamRefusal,
};

pub type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

pub const SPROUT: u16 = 1;
pub const SCRIPTED: u16 = 2;
pub const MUTABLE: u16 = 3;
pub const MUTATED: u16 = 4;
pub const HYBRID: u16 = 5;
pub const GIFT: u16 = 6;
pub const HOLLOW: u16 = 7;

pub const OWN: u8 = 1;
pub const TAUGHT: u8 = 2;
pub const RECRUITED: u8 = 3;
pub const INHERITED: u8 = 4;
pub const UNDEFINED: u8 = 5;
pub const ELDER: u8 = 6;
pub const WARDS: u8 = 7;

pub const HERB: u8 = 1;
pub const SWORD: u8 = 3;
pub const WHIP: u8 = 4;
pub const STAFF: u8 = 5;

pub const INNATE: u32 = 1 << 2;
pub const HUNTER: u32 = 1 << 5;
pub const SAVER: u32 = 1 << 24;
pub const MISER: u32 = 1 << 25;
pub const MASTER: u32 = 1 << 26;

pub struct SpeciesRow {
    pub library_number: u8,
    pub family: u8,
    pub weapon_types: u8,
    pub traits: [u8; 5],
    pub ceilings: [u16; 6],
    pub curves: [[u8; 4]; 6],
    pub group: u8,
    pub resistances: [u8; 31],
}

pub struct EnemyRow {
    pub species: u16,
    pub level: u8,
    pub stats: [u16; 6],
    pub offsets: [i16; 6],
    pub groups: [u8; 3],
}

#[derive(Clone, Copy, Default)]
pub struct Tier {
    pub cost: u16,
    pub skill: u16,
    pub replaced: [u16; 3],
    pub effect: u8,
}

pub struct GroupRow {
    pub max_points: u16,
    pub tiers: [Tier; 10],
}

pub struct ItemRow {
    pub category: u8,
    pub field_effect: u8,
    pub weapon_type: u8,
    pub taught: u8,
    pub bonuses: [u8; 6],
}

pub struct Tables {
    pub species: Vec<SpeciesRow>,
    pub enemies: Vec<EnemyRow>,
    pub groups: Vec<GroupRow>,
    pub items: Vec<ItemRow>,
    pub growth: Vec<u8>,
    pub bonuses: Vec<u8>,
}

pub struct Bytes {
    species: Vec<u8>,
    enemies: Vec<u8>,
    groups: Vec<u8>,
    items: Vec<u8>,
    growth: Vec<u8>,
    bonuses: Vec<u8>,
}

fn table<R, const N: usize>(
    magic: [u8; 4],
    rows: &[R],
    write: impl Fn(&R, &mut [u8; N]),
) -> Vec<u8> {
    let mut bytes = magic.to_vec();
    let count = u32::try_from(rows.len()).unwrap_or(u32::MAX);
    bytes.extend_from_slice(&count.to_le_bytes());
    for row in rows {
        let mut record = [0; N];
        write(row, &mut record);
        bytes.extend_from_slice(&record);
    }
    bytes
}

fn halves(record: &mut [u8], offset: usize, values: &[u16]) {
    let slots = record[offset..].as_chunks_mut::<2>().0;
    for (slot, value) in slots.iter_mut().zip(values) {
        *slot = value.to_le_bytes();
    }
}

fn write_species(row: &SpeciesRow, record: &mut [u8; 136]) {
    record[0] = row.library_number;
    record[4] = row.family << 4;
    record[0x0C] = row.weapon_types;
    record[0x0D..0x12].copy_from_slice(&row.traits);
    halves(record, 0x1C, &row.ceilings);
    record[0x28..0x40].copy_from_slice(row.curves.as_flattened());
    record[0x40] = row.group;
    let pairs = row.resistances[1..].chunks(2);
    for (slot, pair) in record[0x44..0x53].iter_mut().zip(pairs) {
        *slot = pair[0] | pair[1] << 4;
    }
}

fn write_enemy(row: &EnemyRow, record: &mut [u8; 88]) {
    halves(record, 0, &[row.species]);
    record[0x30] = row.level;
    halves(record, 0x34, &row.stats);
    halves(record, 0x44, &row.offsets.map(i16::cast_unsigned));
    record[0x54..0x57].copy_from_slice(&row.groups);
}

fn write_group(row: &GroupRow, record: &mut [u8; 240]) {
    halves(record, 2, &[row.max_points]);
    for (index, tier) in row.tiers.iter().enumerate() {
        halves(record, 6 + 4 * index, &[tier.cost]);
        halves(record, 0x2C + 12 * index, &[tier.skill]);
        halves(record, 0x2E + 12 * index, &tier.replaced);
        record[0xA4 + 4 * index] = tier.effect;
    }
}

fn write_item(row: &ItemRow, record: &mut [u8; 92]) {
    record[0] = row.category;
    record[3] = row.field_effect;
    record[8] = row.weapon_type;
    let [hp, mp, attack, defense, agility, wisdom] = row.bonuses;
    record[0x16..0x1C].copy_from_slice(&[attack, defense, agility, wisdom, hp, mp]);
    if row.taught != 0 {
        record[0x16] = row.taught;
    }
}

pub fn skill(cost: u16, skill: u16, replaced: [u16; 3]) -> Tier {
    Tier {
        cost,
        skill,
        replaced,
        effect: 0,
    }
}

pub fn effect(cost: u16, effect: u8) -> Tier {
    Tier {
        cost,
        effect,
        ..Tier::default()
    }
}

pub fn group(max_points: u16, tiers: &[Tier]) -> GroupRow {
    let mut row = GroupRow {
        max_points,
        tiers: [effect(max_points, 0); 10],
    };
    row.tiers[..tiers.len()].copy_from_slice(tiers);
    row
}

pub fn species(library_number: u8, family: u8, own: u8) -> SpeciesRow {
    let mut resistances = [1; 31];
    resistances[0] = 0;
    resistances[2] = 5;
    resistances[3] = 7;
    SpeciesRow {
        library_number,
        family,
        weapon_types: 0b101,
        traits: [3, 0, 0, 0, 0],
        ceilings: [300, 200, 250, 220, 180, 160],
        curves: [[1, 2, 3, 4], [0; 4], [5; 4], [1; 4], [1; 4], [1; 4]],
        group: own,
        resistances,
    }
}

pub fn enemy(species: u16, level: u8, stats: [u16; 6], groups: [u8; 3]) -> EnemyRow {
    EnemyRow {
        species,
        level,
        stats,
        offsets: [0; 6],
        groups,
    }
}

const fn item(category: u8, weapon_type: u8, bonuses: [u8; 6]) -> ItemRow {
    ItemRow {
        category,
        field_effect: 0,
        weapon_type,
        taught: 0,
        bonuses,
    }
}

fn growth_curves() -> Vec<u8> {
    let mut data = vec![0; ABILITY_TABLE_LEN];
    for (steps, slope) in data.chunks_mut(LEVELS_COUNT).zip(0u8..) {
        steps.fill(slope);
        steps[0] = 200;
    }
    for (step, level) in data[5 * LEVELS_COUNT + 1..].iter_mut().zip(1..=98u8) {
        *step = level % 4;
    }
    data
}

fn skill_groups() -> Vec<GroupRow> {
    let own = [
        skill(3, 10, [0; 3]),
        skill(10, 11, [10, 0, 0]),
        effect(20, 131),
        effect(30, 148),
        effect(40, 191),
    ];
    let recruited = [skill(5, 20, [0; 3]), effect(50, 26)];
    let taught = [effect(10, 25), skill(20, 10, [0; 3])];
    let inherited = [effect(10, 6), effect(100, 27)];
    let elder = [effect(5, 130), effect(75, 187)];
    let wards = [189, 190, 191, 191, 191, 191, 191].map(|code| effect(1, code));
    vec![
        group(0, &[]),
        group(100, &own),
        group(100, &taught),
        group(50, &recruited),
        group(100, &inherited),
        group(0, &[]),
        group(75, &elder),
        group(100, &wards),
    ]
}

impl Tables {
    pub fn synthetic() -> Self {
        let mut bonuses = vec![0; SKILL_BONUS_LEN];
        for (step, amount) in (1u8..=10).enumerate() {
            bonuses[step] = 10 * amount;
            bonuses[12 + step] = amount;
        }
        let book = ItemRow {
            field_effect: 0x1A,
            taught: TAUGHT,
            ..item(0, 0, [0; 6])
        };
        Self {
            species: vec![
                species(0, 0, 0),
                species(1, 1, OWN),
                species(0, 1, OWN),
                species(3, 8, OWN),
                species(4, 8, TAUGHT),
                species(5, 2, OWN),
                species(6, 3, OWN),
                species(0, 8, OWN),
            ],
            enemies: vec![
                enemy(0, 0, [0; 6], [0; 3]),
                enemy(SPROUT, 4, [40, 20, 30, 20, 20, 20], [RECRUITED, 0, 0]),
                enemy(SPROUT, 20, [90, 60, 80, 70, 60, 50], [ELDER, WARDS, 0]),
                enemy(SCRIPTED, 1, [10; 6], [OWN, 0, 0]),
                enemy(MUTABLE, 5, [30; 6], [INHERITED, 0, 0]),
                enemy(GIFT, 8, [2_000, 20, 30, 20, 20, 20], [0; 3]),
                enemy(HOLLOW, 2, [30; 6], [RECRUITED, 0, 0]),
            ],
            groups: skill_groups(),
            items: vec![
                item(0, 0, [0; 6]),
                item(1, 0, [9; 6]),
                book,
                item(2, 0, [0, 0, 7, 0, 0, 0]),
                item(3, 1, [0, 0, 0, 3, 0, 0]),
                item(4, 2, [8, 6, 0, 0, 0, 2]),
            ],
            growth: growth_curves(),
            bonuses,
        }
    }

    pub fn bytes(&self) -> Bytes {
        Bytes {
            species: table(ENMY_KIND_MAGIC, &self.species, write_species),
            enemies: table(BTL_ENMY_MAGIC, &self.enemies, write_enemy),
            groups: table(SKILL_MAGIC, &self.groups, write_group),
            items: table(ITEM_MAGIC, &self.items, write_item),
            growth: self.growth.clone(),
            bonuses: self.bonuses.clone(),
        }
    }
}

impl Bytes {
    pub fn tables(&self) -> TestResult<RosterTables<'_>> {
        Ok(RosterTables {
            species: MonsterSpeciesTable::parse(&self.species)?,
            enemies: BattleEnemyTable::parse(&self.enemies)?,
            growth: AbilityCurveTable::parse(&self.growth)?,
            skill_sets: SkillSetTable::parse(&self.groups)?,
            bonuses: SkillBonusTable::parse(&self.bonuses)?,
            items: ItemTable::parse(&self.items)?,
        })
    }

    pub fn rules(&self) -> TestResult<RosterRules<'_>> {
        Ok(RosterRules::new(self.tables()?)?)
    }
}

pub fn origin(species_id: u16, level: u8, synthesis: u8, groups: &[(u8, u8)]) -> MonsterOrigin {
    let mut origin = MonsterOrigin {
        species_id,
        level,
        synthesis,
        ..MonsterOrigin::default()
    };
    for (slot, &(group, points)) in origin.skill_groups.iter_mut().zip(groups) {
        *slot = SkillGroup { group, points };
    }
    origin
}

pub fn strongest(rules: &RosterRules<'_>, origin: MonsterOrigin) -> TestResult<TeamMember> {
    let [_, stats] = rules.stat_range(&origin, 0)?;
    Ok(TeamMember {
        origin,
        weapon: 0,
        traits: rules.traits(&origin)?,
        stats,
    })
}

pub fn with_stat(stats: FighterStats, at: usize, value: u16) -> FighterStats {
    let mut line = stats.to_array();
    line[at] = value;
    FighterStats::from_array(line)
}

pub fn verdict(rules: &RosterRules<'_>, member: &TeamMember) -> Result<(), MemberFault> {
    match rules.judge(&[*member], &Inventory::default()) {
        Err(TeamRefusal::Member { index: 0, fault }) => Err(fault),
        other => {
            assert_eq!(other, Ok(()));
            Ok(())
        }
    }
}
