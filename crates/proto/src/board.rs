use playdqmj1_sim::{
    EFFECT_COUNT, EffectSet, FoeView, MAX_TEAM_SIZE, MAX_TENSION, MonsterView, STAT_COUNT,
    SideView, Stage, StageSet,
};

use crate::codec::{Reader, Writer};
use crate::error::ProtoError;
use crate::sides::{SPECTATOR_SIDE, check_slot, side_of};
use crate::team::{MAX_STAT_VALUE, is_level};

pub const MAX_FOES: usize = 2 * MAX_TEAM_SIZE;

const MODIFIER_COUNT: usize = EFFECT_COUNT + STAT_COUNT;
const MAX_MODIFIERS_LEN: usize = 4 + MODIFIER_COUNT;
const MAX_MONSTER_LEN: usize = 2 + 1 + 16 + 2 + MAX_MODIFIERS_LEN;
const MAX_FOE_LEN: usize = 2 + 1 + MAX_MODIFIERS_LEN;
pub(crate) const MAX_BOARD_LEN: usize = 4 + MAX_TEAM_SIZE * (MAX_MONSTER_LEN + MAX_FOE_LEN);

const ALIVE: u8 = 1 << 3;
const LEARNED: u8 = 1 << 3;
const HEADWIND: u8 = 1;
const SEALED: u8 = 1 << 1;
const INTERCEPTED: u8 = 1 << 2;
const INTERCEPTOR_SHIFT: u8 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Board {
    allies: [MonsterView; MAX_TEAM_SIZE],
    foes: [FoeView; MAX_FOES],
    ally_mask: u8,
    foe_mask: u8,
    sides: [SideView; 2],
}

impl Board {
    pub fn new(
        allies: &[MonsterView],
        foes: &[FoeView],
        sides: [SideView; 2],
    ) -> Result<Self, ProtoError> {
        let mut board = Self {
            allies: [MonsterView::default(); MAX_TEAM_SIZE],
            foes: [FoeView::default(); MAX_FOES],
            ally_mask: slot_mask(allies.iter().map(|view| view.slot))?,
            foe_mask: slot_mask(foes.iter().map(|view| view.slot))?,
            sides,
        };
        let viewer = board.viewer_mask();
        if board.ally_mask & !viewer != 0 || board.foe_mask & viewer != 0 {
            return Err(ProtoError::InvalidBoard);
        }
        allies.iter().try_for_each(check_monster)?;
        foes.iter().try_for_each(check_foe)?;
        for side in &sides {
            side.interceptor.map(check_slot).transpose()?;
        }
        copy_views(&mut board.allies, allies)?;
        copy_views(&mut board.foes, foes)?;
        Ok(board)
    }

    pub fn allies(&self) -> &[MonsterView] {
        &self.allies[..mask_len(self.ally_mask)]
    }

    pub fn foes(&self) -> &[FoeView] {
        &self.foes[..mask_len(self.foe_mask)]
    }

    pub const fn sides(&self) -> &[SideView; 2] {
        &self.sides
    }

    pub fn viewer(&self) -> u8 {
        let own = self.allies().first();
        own.map_or(SPECTATOR_SIDE, |view| side_of(view.slot))
    }

    fn viewer_mask(&self) -> u8 {
        match self.ally_mask {
            0 => 0,
            mask if mask & 0x0F != 0 => 0x0F,
            _ => 0xF0,
        }
    }
}

fn slot_mask(slots: impl Iterator<Item = u8>) -> Result<u8, ProtoError> {
    let mut mask = 0u8;
    for slot in slots {
        let bit = 1u8 << check_slot(slot)?;
        if mask >= bit {
            return Err(ProtoError::InvalidBoard);
        }
        mask |= bit;
    }
    Ok(mask)
}

const fn mask_len(mask: u8) -> usize {
    mask.count_ones() as usize
}

fn mask_slots(mask: u8) -> impl Iterator<Item = u8> {
    (0..8u8).filter(move |slot| mask & (1 << slot) != 0)
}

fn copy_views<T: Copy>(stored: &mut [T], views: &[T]) -> Result<(), ProtoError> {
    stored
        .get_mut(..views.len())
        .ok_or(ProtoError::InvalidBoard)?
        .copy_from_slice(views);
    Ok(())
}

fn check_monster(view: &MonsterView) -> Result<(), ProtoError> {
    let stats = [
        view.max_hp,
        view.max_mp,
        view.attack,
        view.defense,
        view.agility,
        view.wisdom,
    ];
    let valid = is_level(view.level)
        && view.max_hp >= 1
        && view.hp <= view.max_hp
        && view.mp <= view.max_mp
        && stats.iter().all(|&stat| stat <= MAX_STAT_VALUE)
        && view.tension <= MAX_TENSION;
    if valid {
        Ok(())
    } else {
        Err(ProtoError::InvalidView { slot: view.slot })
    }
}

fn check_foe(view: &FoeView) -> Result<(), ProtoError> {
    let counts_no_turn =
        view.effects == view.effects.without_turns() && view.stages == view.stages.without_turns();
    if view.tension <= MAX_TENSION && counts_no_turn {
        Ok(())
    } else {
        Err(ProtoError::InvalidView { slot: view.slot })
    }
}

pub(crate) fn write_board(w: &mut Writer<'_>, board: &Board) -> Result<(), ProtoError> {
    w.write_u8(board.ally_mask)?;
    w.write_u8(board.foe_mask)?;
    for side in &board.sides {
        w.write_u8(pack_side(*side))?;
    }
    for view in board.allies() {
        write_monster(w, view)?;
    }
    for view in board.foes() {
        write_foe(w, view)?;
    }
    Ok(())
}

pub(crate) fn read_board(r: &mut Reader<'_>) -> Result<Board, ProtoError> {
    let ally_mask = r.read_u8()?;
    let foe_mask = r.read_u8()?;
    let sides = [unpack_side(r.read_u8()?)?, unpack_side(r.read_u8()?)?];
    let mut allies = [MonsterView::default(); MAX_TEAM_SIZE];
    let allies = allies
        .get_mut(..mask_len(ally_mask))
        .ok_or(ProtoError::InvalidBoard)?;
    for (view, slot) in allies.iter_mut().zip(mask_slots(ally_mask)) {
        *view = read_monster(r, slot)?;
    }
    let mut foes = [FoeView::default(); MAX_FOES];
    let foes = foes
        .get_mut(..mask_len(foe_mask))
        .ok_or(ProtoError::InvalidBoard)?;
    for (view, slot) in foes.iter_mut().zip(mask_slots(foe_mask)) {
        *view = read_foe(r, slot)?;
    }
    Board::new(allies, foes, sides)
}

fn pack_side(side: SideView) -> u8 {
    let flag = |set: bool, bit: u8| if set { bit } else { 0 };
    flag(side.headwind, HEADWIND)
        | flag(side.sealed, SEALED)
        | side
            .interceptor
            .map_or(0, |slot| INTERCEPTED | (slot << INTERCEPTOR_SHIFT))
}

fn unpack_side(packed: u8) -> Result<SideView, ProtoError> {
    let slot = packed >> INTERCEPTOR_SHIFT;
    let interceptor = match (packed & INTERCEPTED != 0, slot) {
        (true, slot) => Some(check_slot(slot)?),
        (false, 0) => None,
        (false, _) => return Err(ProtoError::InvalidSideFlags(packed)),
    };
    Ok(SideView {
        headwind: packed & HEADWIND != 0,
        sealed: packed & SEALED != 0,
        interceptor,
    })
}

fn write_monster(w: &mut Writer<'_>, view: &MonsterView) -> Result<(), ProtoError> {
    w.write_u16(view.species_id)?;
    w.write_u8(view.level)?;
    for value in [
        view.hp,
        view.max_hp,
        view.mp,
        view.max_mp,
        view.attack,
        view.defense,
        view.agility,
        view.wisdom,
    ] {
        w.write_u16(value)?;
    }
    let learned = view.learned_skill;
    w.write_u8(view.tension | if learned.is_some() { LEARNED } else { 0 })?;
    learned.map_or(Ok(()), |skill| w.write_u8(skill))?;
    write_modifiers(w, view.stages, &view.effects)
}

fn read_monster(r: &mut Reader<'_>, slot: u8) -> Result<MonsterView, ProtoError> {
    let mut view = MonsterView {
        slot,
        species_id: r.read_u16()?,
        level: r.read_u8()?,
        hp: r.read_u16()?,
        max_hp: r.read_u16()?,
        mp: r.read_u16()?,
        max_mp: r.read_u16()?,
        attack: r.read_u16()?,
        defense: r.read_u16()?,
        agility: r.read_u16()?,
        wisdom: r.read_u16()?,
        ..MonsterView::default()
    };
    let packed = r.read_u8()?;
    view.tension = packed & !LEARNED;
    if packed & LEARNED != 0 {
        view.learned_skill = Some(r.read_u8()?);
    }
    (view.stages, view.effects) = read_modifiers(r)?;
    Ok(view)
}

fn write_foe(w: &mut Writer<'_>, view: &FoeView) -> Result<(), ProtoError> {
    w.write_u16(view.species_id)?;
    w.write_u8(view.tension | if view.alive { ALIVE } else { 0 })?;
    write_modifiers(w, view.stages, &view.effects)
}

fn read_foe(r: &mut Reader<'_>, slot: u8) -> Result<FoeView, ProtoError> {
    let species_id = r.read_u16()?;
    let packed = r.read_u8()?;
    let (stages, effects) = read_modifiers(r)?;
    Ok(FoeView {
        slot,
        species_id,
        alive: packed & ALIVE != 0,
        tension: packed & !ALIVE,
        stages,
        effects,
    })
}

fn write_modifiers(
    w: &mut Writer<'_>,
    stages: StageSet,
    effects: &EffectSet,
) -> Result<(), ProtoError> {
    let mut packed = [0u8; MODIFIER_COUNT];
    let (packed_effects, packed_stages) = packed.split_at_mut(EFFECT_COUNT);
    packed_effects.copy_from_slice(effects.as_bytes());
    for (byte, stage) in packed_stages.iter_mut().zip(stages.stages()) {
        *byte = (stage.level.to_le_bytes()[0] << 4) | stage.turns;
    }
    let present = |(index, byte): (usize, &u8)| u32::from(*byte != 0) << index;
    w.write_u32(packed.iter().enumerate().map(present).sum())?;
    for byte in packed.iter().filter(|byte| **byte != 0) {
        w.write_u8(*byte)?;
    }
    Ok(())
}

fn read_modifiers(r: &mut Reader<'_>) -> Result<(StageSet, EffectSet), ProtoError> {
    let mask = r.read_u32()?;
    if mask >> MODIFIER_COUNT != 0 {
        return Err(ProtoError::InvalidModifiers);
    }
    let mut packed = [0u8; MODIFIER_COUNT];
    for (index, byte) in packed.iter_mut().enumerate() {
        if mask & (1 << index) != 0 {
            *byte = r.read_u8()?;
            if *byte == 0 {
                return Err(ProtoError::InvalidModifiers);
            }
        }
    }
    let mut effects = [0u8; EFFECT_COUNT];
    let mut stages = [Stage::default(); STAT_COUNT];
    let (packed_effects, packed_stages) = packed.split_at(EFFECT_COUNT);
    effects.copy_from_slice(packed_effects);
    for (stage, &byte) in stages.iter_mut().zip(packed_stages) {
        *stage = Stage {
            level: i8::from_le_bytes([byte]) >> 4,
            turns: byte & 0x0F,
        };
    }
    Ok((
        StageSet::from_stages(stages).map_err(|_| ProtoError::InvalidModifiers)?,
        EffectSet::from_bytes(effects).map_err(|_| ProtoError::InvalidModifiers)?,
    ))
}
