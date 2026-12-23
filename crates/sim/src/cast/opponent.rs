use playdqmj1_formats::tables::monster::{BattleEnemy, MonsterSpecies};

use crate::cast::{BattleCast, BattleKind, CastError, absent};

const AILMENT_ODDS: [u32; 4] = [0, 1, 2, 4];
const NAMES_PER_SPECIES: u16 = 4;
const ROVING_SCOUT_RATE: u8 = 50;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gender {
    Positive,
    Negative,
    Neutral,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpeningAilment {
    Sleep { roll: u8 },
    Paralysis { roll: u8 },
    Confusion { roll: u8 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Opponent<'a> {
    pub sheet: u16,
    pub enemy: BattleEnemy<'a>,
    pub species: MonsterSpecies<'a>,
    pub hp: u16,
    pub gender: Gender,
    pub ailment: Option<OpeningAilment>,
    pub name: Option<u16>,
    pub scout_rate: u8,
    pub mark: u8,
}

impl<'a> BattleCast<'a> {
    pub(super) fn opponent(
        &self,
        kind: BattleKind,
        forced: Option<Gender>,
        sheet: u16,
        mark: u8,
        random: &mut impl FnMut() -> u32,
    ) -> Result<Opponent<'a>, CastError> {
        let enemy = self.enemies.get(usize::from(sheet));
        let enemy = enemy.ok_or_else(|| absent("BtlEnmyPrm", sheet))?;
        let id = enemy.species_id();
        let species = self.species.get(usize::from(id)).filter(|_| id != 0);
        let species = species.ok_or_else(|| absent("EnmyKindTbl", id))?;
        Ok(Opponent {
            sheet,
            enemy,
            species,
            gender: gender(kind, forced, random),
            hp: opening_hp(kind, enemy.stats()[0], random),
            ailment: opening_ailment(sheet, enemy, random)?,
            name: kind.has_master().then(|| drawn_name(id, random)),
            scout_rate: scout_rate(kind, enemy),
            mark: if mark == 0 { enemy.mark() } else { mark },
        })
    }
}

fn gender(kind: BattleKind, forced: Option<Gender>, random: &mut impl FnMut() -> u32) -> Gender {
    let drawn = match random() % 17 {
        0..8 => Gender::Positive,
        8..16 => Gender::Negative,
        _ => Gender::Neutral,
    };
    forced
        .filter(|_| matches!(kind, BattleKind::Encounter | BattleKind::RovingMaster))
        .unwrap_or(drawn)
}

fn opening_hp(kind: BattleKind, max: u16, random: &mut impl FnMut() -> u32) -> u16 {
    let hp = if kind == BattleKind::Encounter {
        let percent = 80 + random() % 21;
        u16::try_from(u32::from(max) * percent / 100).unwrap_or(max)
    } else {
        max
    };
    hp.max(1)
}

fn opening_ailment(
    sheet: u16,
    enemy: BattleEnemy<'_>,
    random: &mut impl FnMut() -> u32,
) -> Result<Option<OpeningAilment>, CastError> {
    let (kind, rank) = enemy.opening_ailment();
    let odds = AILMENT_ODDS.get(usize::from(rank));
    let odds = *odds.ok_or(CastError::UnknownAilmentOdds { sheet, rank })?;
    if random() & 3 >= odds {
        return Ok(None);
    }
    let mut roll = || (random() & 7) as u8;
    Ok(match kind {
        1 => Some(OpeningAilment::Sleep { roll: roll() }),
        2 => Some(OpeningAilment::Paralysis { roll: roll() }),
        3 => Some(OpeningAilment::Confusion { roll: roll() }),
        _ => None,
    })
}

fn drawn_name(species: u16, random: &mut impl FnMut() -> u32) -> u16 {
    let rank = (random() & 3) as u16;
    species.saturating_sub(1).saturating_mul(NAMES_PER_SPECIES) + rank
}

fn scout_rate(kind: BattleKind, enemy: BattleEnemy<'_>) -> u8 {
    match (kind, enemy.species_id()) {
        (BattleKind::RovingMaster, 174 | 336..=344) => 0,
        (BattleKind::RovingMaster, _) => ROVING_SCOUT_RATE,
        _ => enemy.scout_rate(),
    }
}
