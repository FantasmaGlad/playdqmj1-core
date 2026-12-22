use playdqmj1_sim::{
    FighterStats, Inventory, ItemStack, MAX_ITEM_STACKS, MAX_LEVEL, MAX_TEAM_SIZE, MAX_VITALITY,
    MonsterOrigin, SKILL_GROUP_COUNT, SkillGroup, TeamMember, Traits,
};

use crate::codec::{Reader, Writer};
use crate::error::ProtoError;

pub const MAX_STAT_VALUE: u16 = MAX_VITALITY;
pub const MAX_SKILL_POINTS: u8 = 100;

const ORIGIN_LEN: usize = 4 + 2 * SKILL_GROUP_COUNT;
const STATS_LEN: usize = 12;
const MEMBER_LEN: usize = ORIGIN_LEN + 1 + 4 + STATS_LEN;
const MAX_INVENTORY_LEN: usize = 1 + 2 * MAX_ITEM_STACKS;
pub(crate) const MAX_TEAM_LEN: usize = 1 + MAX_TEAM_SIZE * MEMBER_LEN + MAX_INVENTORY_LEN;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Team {
    members: [TeamMember; MAX_TEAM_SIZE],
    count: u8,
    items: Inventory,
}

impl Team {
    pub fn new(members: &[TeamMember], items: Inventory) -> Result<Self, ProtoError> {
        let count = check_team_size(members.len())?;
        let mut team = Self {
            members: [TeamMember::default(); MAX_TEAM_SIZE],
            count,
            items,
        };
        for (index, member) in (0u8..).zip(members) {
            check_origin(&member.origin, index)?;
            check_stats(&member.stats, index)?;
            team.members[usize::from(index)] = *member;
        }
        Ok(team)
    }

    pub fn members(&self) -> &[TeamMember] {
        &self.members[..usize::from(self.count)]
    }

    pub const fn items(&self) -> &Inventory {
        &self.items
    }
}

fn check_team_size(count: usize) -> Result<u8, ProtoError> {
    match u8::try_from(count) {
        Ok(size) if (1..=MAX_TEAM_SIZE).contains(&count) => Ok(size),
        _ => Err(ProtoError::InvalidTeamSize {
            count,
            max: MAX_TEAM_SIZE,
        }),
    }
}

pub(crate) const fn is_level(level: u8) -> bool {
    level >= 1 && level <= MAX_LEVEL
}

fn check_origin(origin: &MonsterOrigin, index: u8) -> Result<(), ProtoError> {
    let groups_valid = origin
        .skill_groups
        .iter()
        .all(|skill| skill.points <= MAX_SKILL_POINTS && (skill.group != 0 || skill.points == 0));
    if is_level(origin.level) && groups_valid {
        Ok(())
    } else {
        Err(ProtoError::InvalidOrigin { index })
    }
}

fn check_stats(stats: &FighterStats, index: u8) -> Result<(), ProtoError> {
    let line = stats.to_array();
    if stats.max_hp >= 1 && line.iter().all(|&stat| stat <= MAX_STAT_VALUE) {
        Ok(())
    } else {
        Err(ProtoError::InvalidStats { index })
    }
}

pub(crate) fn write_team(w: &mut Writer<'_>, team: &Team) -> Result<(), ProtoError> {
    w.write_u8(team.count)?;
    for member in team.members() {
        write_member(w, member)?;
    }
    write_inventory(w, &team.items)
}

pub(crate) fn read_team(r: &mut Reader<'_>) -> Result<Team, ProtoError> {
    let count = usize::from(check_team_size(usize::from(r.read_u8()?))?);
    let mut members = [TeamMember::default(); MAX_TEAM_SIZE];
    for member in &mut members[..count] {
        *member = read_member(r)?;
    }
    Team::new(&members[..count], read_inventory(r)?)
}

fn write_member(w: &mut Writer<'_>, member: &TeamMember) -> Result<(), ProtoError> {
    write_origin(w, &member.origin)?;
    w.write_u8(member.weapon)?;
    w.write_u32(member.traits.bits())?;
    for stat in member.stats.to_array() {
        w.write_u16(stat)?;
    }
    Ok(())
}

fn read_member(r: &mut Reader<'_>) -> Result<TeamMember, ProtoError> {
    let origin = read_origin(r)?;
    let weapon = r.read_u8()?;
    let traits = r.read_u32()?;
    let mut stats = [0; STATS_LEN / 2];
    for stat in &mut stats {
        *stat = r.read_u16()?;
    }
    Ok(TeamMember {
        origin,
        weapon,
        traits: Traits::from_bits(traits).ok_or(ProtoError::InvalidTraits(traits))?,
        stats: FighterStats::from_array(stats),
    })
}

fn write_origin(w: &mut Writer<'_>, origin: &MonsterOrigin) -> Result<(), ProtoError> {
    w.write_u16(origin.species_id)?;
    w.write_u8(origin.level)?;
    w.write_u8(origin.synthesis)?;
    for skill in &origin.skill_groups {
        w.write_slice(&[skill.group, skill.points])?;
    }
    Ok(())
}

fn read_origin(r: &mut Reader<'_>) -> Result<MonsterOrigin, ProtoError> {
    let mut origin = MonsterOrigin {
        species_id: r.read_u16()?,
        level: r.read_u8()?,
        synthesis: r.read_u8()?,
        ..MonsterOrigin::default()
    };
    for skill in &mut origin.skill_groups {
        let [group, points] = r.read_array()?;
        *skill = SkillGroup { group, points };
    }
    Ok(origin)
}

fn write_inventory(w: &mut Writer<'_>, items: &Inventory) -> Result<(), ProtoError> {
    let stacks = items.as_slice();
    let count = stacks.len();
    w.write_u8(u8::try_from(count).map_err(|_| ProtoError::CountTooLarge(count))?)?;
    for stack in stacks {
        w.write_slice(&[stack.item_id, stack.count])?;
    }
    Ok(())
}

fn read_inventory(r: &mut Reader<'_>) -> Result<Inventory, ProtoError> {
    let count = usize::from(r.read_u8()?);
    let mut stacks = [ItemStack::default(); MAX_ITEM_STACKS];
    let used = stacks
        .get_mut(..count)
        .ok_or(ProtoError::InvalidInventory)?;
    for stack in &mut *used {
        let [item_id, count] = r.read_array()?;
        *stack = ItemStack { item_id, count };
    }
    Inventory::new(used).map_err(|_| ProtoError::InvalidInventory)
}
