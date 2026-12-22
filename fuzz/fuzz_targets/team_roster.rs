#![no_main]

use libfuzzer_sys::fuzz_target;
use playdqmj1_core::formats::tables::growth::{ABILITY_TABLE_LEN, AbilityCurveTable};
use playdqmj1_core::formats::tables::item::{ITEM_MAGIC, ItemTable};
use playdqmj1_core::formats::tables::monster::{
    BTL_ENMY_MAGIC, BattleEnemyTable, ENMY_KIND_MAGIC, MonsterSpeciesTable,
};
use playdqmj1_core::formats::tables::skill::{
    SKILL_BONUS_LEN, SKILL_MAGIC, SkillBonusTable, SkillSetTable,
};
use playdqmj1_core::proto::{
    ClientMessage, Incoming, League, MAX_CLIENT_FRAME, QueueJoin, Team, TeamFault,
    decode_client_frame, encode_client_frame,
};
use playdqmj1_core::sim::{
    BattleMode, BattlePrng, BattleState, FighterSpec, FighterStats, Inventory, ItemStack,
    MemberFault, MonsterOrigin, RosterRules, RosterTables, SkillGroup, TeamMember, TeamRefusal,
    TeamSpec, Traits,
};

const CHOICES_LEN: usize = 64;

struct Source<'a> {
    bytes: &'a [u8],
    noise: u64,
}

fn sources(data: &[u8]) -> [Source<'_>; 2] {
    let mix = |hash: u64, &byte: &u8| (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01B3);
    let noise = data.iter().fold(0xCBF2_9CE4_8422_2325, mix);
    let (choices, contents) = data.split_at(data.len().min(CHOICES_LEN));
    [(choices, noise), (contents, !noise)].map(|(bytes, noise)| Source { bytes, noise })
}

impl Source<'_> {
    fn byte(&mut self) -> u8 {
        if let Some((&first, rest)) = self.bytes.split_first() {
            self.bytes = rest;
            return first;
        }
        let step = self.noise.wrapping_mul(0x5851_F42D_4C95_7F2D);
        self.noise = step.wrapping_add(1);
        self.noise.to_be_bytes()[0]
    }

    fn bytes(&mut self, len: usize, mask: u8) -> Vec<u8> {
        (0..len).map(|_| self.byte() & mask).collect()
    }

    fn half(&mut self) -> u16 {
        u16::from_le_bytes([self.byte(), self.byte()])
    }

    fn below(&mut self, bound: u8) -> u8 {
        self.byte() % bound
    }

    fn between(&mut self, low: u16, high: u16) -> u16 {
        match self.below(4) {
            0 => low,
            1 => high,
            _ => low + self.half() % (high - low + 1),
        }
    }

    fn pick<T: Copy>(&mut self, values: &[T]) -> T {
        values[usize::from(self.byte()) % values.len()]
    }
}

struct Tables {
    counts: [u8; 4],
    species: Vec<u8>,
    enemies: Vec<u8>,
    skill_sets: Vec<u8>,
    items: Vec<u8>,
    growth: Vec<u8>,
    bonuses: Vec<u8>,
}

fn table<const N: usize>(
    magic: [u8; 4],
    count: u8,
    contents: &mut Source<'_>,
    repair: impl Fn(&mut [u8; N]),
) -> Vec<u8> {
    let mut bytes = magic.to_vec();
    bytes.extend_from_slice(&u32::from(count).to_le_bytes());
    for _ in 0..count {
        let mut record: [u8; N] = core::array::from_fn(|_| contents.byte());
        repair(&mut record);
        bytes.extend_from_slice(&record);
    }
    bytes
}

fn repair_stats(line: &mut [u8]) {
    for high in line.iter_mut().skip(1).step_by(2) {
        if *high < 0xE0 {
            *high &= 0x03;
        }
    }
}

fn repair_species(record: &mut [u8; 136], groups: u8) {
    record[4] = (record[4] % 9) << 4;
    for byte in &mut record[0x0D..0x12] {
        *byte %= 28;
    }
    record[0x1C] |= 1;
    repair_stats(&mut record[0x1C..0x28]);
    for byte in &mut record[0x28..0x40] {
        *byte %= 32;
    }
    record[0x40] %= groups;
    for byte in &mut record[0x44..0x53] {
        *byte &= 0x77;
    }
}

fn repair_enemy(record: &mut [u8; 88], species: u8, groups: u8) {
    record[0] %= species;
    record[1] = 0;
    record[0x30] %= 60;
    repair_stats(&mut record[0x34..0x40]);
    for at in (0x45..0x50).step_by(2) {
        record[at] = [0, 0xFF][usize::from(record[at] & 1)];
    }
    for group in &mut record[0x54..0x57] {
        *group %= groups;
    }
}

fn repair_item(record: &mut [u8; 92]) {
    record[0] %= 5;
    record[3] = if record[3].is_multiple_of(4) { 0x1A } else { 0 };
    record[8] %= 9;
    record[0x16] %= 10;
}

fn repair_skill_set(record: &mut [u8; 240]) {
    record[2] %= 101;
    record[3] = 0;
    for tier in 0..10 {
        record[7 + 4 * tier] = 0;
        for at in [0x2D, 0x2F, 0x31, 0x33] {
            record[at + 12 * tier] = 0;
        }
        let code = &mut record[0xA4 + 4 * tier];
        *code = match *code {
            code @ (0..=27 | 128..=214) => code,
            code => code % 28,
        };
    }
}

impl Tables {
    fn build(choices: &mut Source<'_>, contents: &mut Source<'_>) -> Self {
        let raw = choices.below(16);
        let counts @ [species, enemies, groups, items] = [
            choices.below(8) + 4,
            choices.below(12),
            choices.below(8) + 4,
            choices.below(8),
        ];
        Self {
            counts,
            species: table(ENMY_KIND_MAGIC, species, contents, |record| {
                if raw != 0 {
                    repair_species(record, groups);
                }
            }),
            enemies: table(BTL_ENMY_MAGIC, enemies, contents, |record| {
                if raw != 1 {
                    repair_enemy(record, species, groups);
                }
            }),
            skill_sets: table(SKILL_MAGIC, groups, contents, |record| {
                if raw != 2 {
                    repair_skill_set(record);
                }
            }),
            items: table(ITEM_MAGIC, items, contents, |record| {
                if raw != 3 {
                    repair_item(record);
                }
            }),
            growth: contents.bytes(ABILITY_TABLE_LEN, if raw == 4 { 255 } else { 15 }),
            bonuses: contents.bytes(SKILL_BONUS_LEN, 255),
        }
    }

    fn parse(&self) -> RosterTables<'_> {
        RosterTables {
            species: MonsterSpeciesTable::parse(&self.species).expect("species"),
            enemies: BattleEnemyTable::parse(&self.enemies).expect("enemies"),
            growth: AbilityCurveTable::parse(&self.growth).expect("growth"),
            skill_sets: SkillSetTable::parse(&self.skill_sets).expect("skill sets"),
            bonuses: SkillBonusTable::parse(&self.bonuses).expect("bonuses"),
            items: ItemTable::parse(&self.items).expect("items"),
        }
    }
}

struct Breeder<'t> {
    tables: RosterTables<'t>,
    rules: RosterRules<'t>,
}

impl Breeder<'_> {
    fn max_points(&self, group: u8) -> u8 {
        let set = self.tables.skill_sets.get(usize::from(group));
        let max = set.filter(|_| group != 0).map_or(0, |set| set.max_points());
        u8::try_from(max).unwrap_or(u8::MAX)
    }

    fn is_playable(&self, species_id: u16) -> bool {
        let species = self.tables.species.get(usize::from(species_id));
        species_id != 0 && species.is_some_and(|species| species.library_number() != 0)
    }

    fn family(&self, species_id: u16) -> Option<u8> {
        let species = self.tables.species.get(usize::from(species_id));
        species.map(|species| species.family())
    }

    fn any_species(&self, source: &mut Source<'_>) -> u16 {
        u16::from(source.byte()) % self.tables.species.len() as u16
    }

    fn mutated(&self, source: &mut Source<'_>, species_id: u16) -> u16 {
        let other = self.any_species(source);
        let changes = self.family(species_id) == Some(8) && self.family(other) == Some(8);
        if changes && self.is_playable(other) {
            other
        } else {
            species_id
        }
    }

    fn taught_group(&self, source: &mut Source<'_>) -> Option<u8> {
        let item = self.tables.items.get(usize::from(source.below(8)))?;
        (item.field_effect() == 0x1A).then(|| item.taught_skill_group())
    }

    fn recruit(&self, source: &mut Source<'_>) -> Option<MonsterOrigin> {
        let row = usize::from(source.byte()) % self.tables.enemies.len().max(1);
        let entry = self.tables.enemies.get(row)?;
        let level = 1.max(entry.level());
        (level <= 50 && self.is_playable(entry.species_id())).then_some(())?;
        let level = 50.min(level + source.pick(&[0, 0, 1, 10, 49]));
        let species_id = self.mutated(source, entry.species_id());
        let mut groups = entry.skill_groups();
        if source.below(3) == 0 {
            let own = self.tables.species.get(usize::from(species_id))?;
            groups = [own.skill_group(), 0, 0];
        }
        if let Some(taught) = self.taught_group(source) {
            let slot = groups.iter().position(|&group| group == 0);
            groups[slot.unwrap_or(usize::from(source.below(3)))] = taught;
        }
        let born_empty = entry.skill_groups() == [0; 3];
        (born_empty || groups[0] != 0).then_some(())?;
        self.with_groups(source, groups, species_id, level, 0)
    }

    fn child(&self, source: &mut Source<'_>) -> Option<MonsterOrigin> {
        let synthesis = source.pick(&[1, 4, 5, 9, 10, 99]);
        let limit = match synthesis {
            1..=4 => 50,
            5..=9 => 75,
            _ => 99,
        };
        let species_id = self.any_species(source);
        let level = source.below(limit) + 1;
        let mut groups = [0; 3];
        let mut used = 0;
        for _ in 0..groups.len() {
            let group = source.below(12);
            if self.max_points(group) > 0 && !groups.contains(&group) {
                groups[used] = group;
                used += 1;
            }
        }
        (used > 0).then_some(())?;
        self.with_groups(source, groups, species_id, level, synthesis)
    }

    fn with_groups(
        &self,
        source: &mut Source<'_>,
        groups: [u8; 3],
        species_id: u16,
        level: u8,
        synthesis: u8,
    ) -> Option<MonsterOrigin> {
        let used = groups.iter().take_while(|&&group| group != 0).count();
        let (chosen, empty) = groups.split_at(used);
        let distinct = (1..used).all(|at| !chosen[..at].contains(&chosen[at]));
        let defined = chosen.iter().all(|&group| self.max_points(group) > 0);
        let packed = empty.iter().all(|&group| group == 0);
        let legal = distinct && defined && packed && self.is_playable(species_id);
        legal.then(|| MonsterOrigin {
            species_id,
            level,
            synthesis,
            skill_groups: groups.map(|group| SkillGroup {
                group,
                points: match self.max_points(group) {
                    0 => 0,
                    max => source.pick(&[0, max / 2, max]),
                },
            }),
        })
    }

    fn left_over(&self, source: &mut Source<'_>) -> u32 {
        let set = self.tables.skill_sets.get(usize::from(source.below(12)));
        let tier = set.and_then(|set| set.tier(usize::from(source.below(10))));
        tier.map_or(0, |tier| Traits::bit(tier.effect))
    }

    fn weapon(&self, source: &mut Source<'_>, species_id: u16, traits: u32) -> u8 {
        let id = source.below(8);
        let species = self.tables.species.get(usize::from(species_id));
        let types = species.map_or(0, |species| u32::from(species.weapon_types()));
        let item = self.tables.items.get(usize::from(id));
        let suits = item.is_some_and(|item| {
            let kind = 1u32.checked_shl(u32::from(item.weapon_type())).unwrap_or(0);
            item.category() >= 2 && (types & kind != 0 || traits & Traits::WEAPON_MASTER != 0)
        });
        if suits { id } else { 0 }
    }

    fn legal_member(&self, source: &mut Source<'_>) -> Option<TeamMember> {
        let bred = source.below(2) == 0;
        let origin = if bred {
            self.child(source)?
        } else {
            self.recruit(source)?
        };
        let mut traits = self.rules.traits(&origin).expect("legal origin").bits();
        if bred {
            traits |= self.left_over(source);
        }
        if traits & Traits::MP_MISER != 0 {
            traits &= !Traits::MP_SAVER;
        }
        let weapon = self.weapon(source, origin.species_id, traits);
        let [low, high] = self
            .rules
            .stat_range(&origin, weapon)
            .expect("legal origin");
        let (low, high) = (low.to_array(), high.to_array());
        (low[0] <= high[0]).then(|| TeamMember {
            origin,
            weapon,
            traits: Traits::from_bits(traits).expect("known traits"),
            stats: FighterStats::from_array(core::array::from_fn(|at| {
                source.between(low[at], high[at])
            })),
        })
    }
}

fn wild_origin(source: &mut Source<'_>) -> MonsterOrigin {
    MonsterOrigin {
        species_id: source.half() % 12,
        level: source.pick(&[0, 1, 50, 51, 75, 76, 99, 100, 255]),
        synthesis: source.pick(&[0, 4, 5, 9, 10, 99, 100, 255]),
        skill_groups: core::array::from_fn(|_| SkillGroup {
            group: source.below(12),
            points: source.byte(),
        }),
    }
}

fn tampered(source: &mut Source<'_>, mut member: TeamMember) -> TeamMember {
    let stat = usize::from(source.below(6));
    let mut stats = member.stats.to_array();
    match source.below(8) {
        0 => member.origin = wild_origin(source),
        1 => member.origin.level = source.byte(),
        2 => member.origin.synthesis = source.byte(),
        3 => member.origin.species_id = source.half(),
        4 => member.origin.skill_groups[stat / 2].group = source.byte(),
        5 => member.weapon = source.byte(),
        6 => {
            let noise = 1 << source.below(27);
            let bits = member.traits.bits() ^ noise;
            member.traits = Traits::from_bits(bits).expect("known traits");
        }
        _ => stats[stat] = source.half(),
    }
    member.stats = FighterStats::from_array(stats);
    member
}

fn rebuilt(fighter: &FighterSpec, member: &TeamMember) -> TeamMember {
    TeamMember {
        origin: MonsterOrigin {
            species_id: fighter.species_id,
            level: fighter.level,
            ..member.origin
        },
        weapon: fighter.weapon,
        traits: fighter.traits,
        stats: FighterStats {
            max_hp: fighter.max_hp,
            max_mp: fighter.max_mp,
            attack: fighter.attack,
            defense: fighter.defense,
            agility: fighter.agility,
            wisdom: fighter.wisdom,
        },
    }
}

fn received(team: Team) -> Team {
    let league = League::Vanilla;
    let message = ClientMessage::QueueJoin(QueueJoin { league, team });
    let mut frame = [0; MAX_CLIENT_FRAME];
    let len = encode_client_frame(&message, &mut frame).expect("valid team");
    match decode_client_frame(&frame[..len]) {
        Ok(Incoming::Message(ClientMessage::QueueJoin(join))) => join.team,
        other => panic!("unexpected {other:?}"),
    }
}

fn check_accepted(rules: &RosterRules<'_>, members: &[TeamMember]) {
    let team = Team::new(members, Inventory::default()).expect("accepted team");
    let copy = received(team);
    assert_eq!(copy, team);
    assert_eq!(rules.judge(copy.members(), copy.items()), Ok(()));
    let derive = |member| rules.fighter(member).expect("accepted member");
    let fighters: Vec<FighterSpec> = copy.members().iter().map(derive).collect();
    for (fighter, member) in fighters.iter().zip(members) {
        assert_eq!(rebuilt(fighter, member), *member);
        let [low, high] = rules
            .stat_range(&member.origin, member.weapon)
            .expect("range");
        let limits = low.to_array().into_iter().zip(high.to_array());
        let mut stats = member.stats.to_array().into_iter().zip(limits);
        assert!(stats.all(|(stat, (low, high))| low <= stat && stat <= high));
    }
    let items = Inventory::default();
    let side = TeamSpec {
        fighters: &fighters,
        items,
    };
    let start = BattleState::start(BattleMode::WifiSynced, BattlePrng::default(), [side, side]);
    assert!(start.is_ok());
}

fn check_derived(rules: &RosterRules<'_>, origin: MonsterOrigin) {
    let Ok([low, high]) = rules.stat_range(&origin, 0) else {
        return;
    };
    let traits = rules.traits(&origin).expect("known groups");
    let member = TeamMember {
        origin,
        weapon: 0,
        traits,
        stats: high,
    };
    let verdict = rules.judge(&[member], &Inventory::default());
    if let Err(TeamRefusal::Member { fault, .. }) = verdict {
        let impossible = high.max_hp < low.max_hp && fault == MemberFault::Stats;
        assert!(impossible || !matches!(fault, MemberFault::Traits | MemberFault::Stats));
    }
}

fuzz_target!(|data: &[u8]| {
    let [mut source, mut contents] = sources(data);
    let bytes = Tables::build(&mut source, &mut contents);
    let tables = bytes.parse();
    let rules = match RosterRules::new(tables) {
        Ok(rules) => rules,
        Err(error) => {
            assert!(error.row < usize::from(bytes.counts[0].max(bytes.counts[2])));
            return;
        }
    };
    let breeder = Breeder { tables, rules };
    let nothing = Inventory::default();
    let mut members = Vec::new();
    for _ in 0..source.below(5) {
        let legal = breeder.legal_member(&mut source);
        if let Some(member) = legal {
            assert_eq!(rules.judge(&[member], &nothing), Ok(()), "{member:?}");
        }
        let member = legal.unwrap_or_default();
        members.push(if source.below(8) == 0 {
            tampered(&mut source, member)
        } else {
            member
        });
    }
    for member in &members {
        check_derived(&rules, member.origin);
        let _ = rules.fighter(member);
    }
    let stack = ItemStack {
        item_id: source.byte(),
        count: 1,
    };
    let held = Inventory::new(&[stack]).expect("one stack");
    assert!(rules.judge(&members, &held).is_err());
    match rules.judge(&members, &nothing) {
        Ok(()) => check_accepted(&rules, &members),
        Err(refusal) => assert!(TeamFault::ALL.contains(&refusal.into())),
    }
});
