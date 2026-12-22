use playdqmj1_sim::{MemberFault, SimError, TeamRefusal};

use crate::codec::{Reader, Writer};
use crate::coded::coded_enum;
use crate::error::ProtoError;

coded_enum! {
    ProtocolErrorCode: u8, as_u8, InvalidErrorCode {
        MalformedFrame = 1,
        UnsupportedVersion = 2,
        AuthFailed = 3,
        RateLimited = 4,
        InvalidTeam = 5,
        RoomNotFound = 6,
        RoomFull = 7,
        NotInMatch = 8,
        InvalidTurn = 9,
        InvalidAction = 10,
        InternalError = 11,
        Draining = 12,
        AlreadyEngaged = 13,
        NothingToResume = 14,
    }
}

coded_enum! {
    ActionFault: u16, as_u16, InvalidErrorDetail {
        OtherSide = 1,
        EmptySlot = 2,
        FaintedActor = 3,
        ImpossibleTarget = 4,
        UnknownSkill = 5,
        UnsupportedSkill = 6,
        NotEnoughMp = 7,
        MissingItem = 8,
        DuplicateOrder = 9,
        MissingOrder = 10,
    }
}

coded_enum! {
    TeamFault: u16, as_u16, InvalidErrorDetail {
        Size = 1,
        Items = 2,
        Species = 3,
        Synthesis = 4,
        Level = 5,
        SkillGroups = 6,
        SkillPoints = 7,
        Origin = 8,
        Traits = 9,
        Weapon = 10,
        Stats = 11,
    }
}

impl From<MemberFault> for TeamFault {
    fn from(fault: MemberFault) -> Self {
        match fault {
            MemberFault::Species => Self::Species,
            MemberFault::Synthesis => Self::Synthesis,
            MemberFault::Level => Self::Level,
            MemberFault::Groups => Self::SkillGroups,
            MemberFault::Points => Self::SkillPoints,
            MemberFault::Origin => Self::Origin,
            MemberFault::Traits => Self::Traits,
            MemberFault::Weapon => Self::Weapon,
            MemberFault::Stats => Self::Stats,
        }
    }
}

impl From<TeamRefusal> for TeamFault {
    fn from(refusal: TeamRefusal) -> Self {
        match refusal {
            TeamRefusal::Size { .. } => Self::Size,
            TeamRefusal::Items => Self::Items,
            TeamRefusal::Member { fault, .. } => fault.into(),
        }
    }
}

impl ActionFault {
    pub const fn from_order_error(error: SimError) -> Option<Self> {
        match error {
            SimError::OtherSide { .. } => Some(Self::OtherSide),
            SimError::InvalidSlot { .. } | SimError::InactiveSlot { .. } => Some(Self::EmptySlot),
            SimError::FallenActor { .. } => Some(Self::FaintedActor),
            SimError::InvalidTarget { .. } => Some(Self::ImpossibleTarget),
            SimError::InvalidTokugi { .. } | SimError::UnknownSkill { .. } => {
                Some(Self::UnknownSkill)
            }
            SimError::NotAnItemSlot { .. }
            | SimError::UnsupportedFormula { .. }
            | SimError::UnsupportedItem { .. }
            | SimError::UnsupportedInSolo { .. } => Some(Self::UnsupportedSkill),
            SimError::InsufficientMp { .. } => Some(Self::NotEnoughMp),
            SimError::InvalidItem { .. } | SimError::ItemUnavailable { .. } => {
                Some(Self::MissingItem)
            }
            SimError::DuplicateActor { .. } => Some(Self::DuplicateOrder),
            SimError::MissingOrder { .. } => Some(Self::MissingOrder),
            SimError::MissingCatalog { .. }
            | SimError::IncompleteCatalog { .. }
            | SimError::BattleOver
            | SimError::InvalidSide { .. }
            | SimError::ScriptedFighter { .. }
            | SimError::InvalidMind { .. }
            | SimError::InvalidFighter { .. }
            | SimError::InvalidTeamSize { .. }
            | SimError::TooManyActions { .. }
            | SimError::EventBufferFull { .. }
            | SimError::InvalidEffects
            | SimError::InvalidStages
            | SimError::InvalidSkills
            | SimError::InvalidInventory => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorDetail {
    Team(TeamFault),
    Action(ActionFault),
    Other(u16),
}

impl ErrorDetail {
    pub fn from_raw(code: ProtocolErrorCode, raw: u16) -> Result<Self, ProtoError> {
        match code {
            ProtocolErrorCode::InvalidTeam => TeamFault::from_raw(raw).map(Self::Team),
            ProtocolErrorCode::InvalidAction => ActionFault::from_raw(raw).map(Self::Action),
            _ => Ok(Self::Other(raw)),
        }
    }

    pub const fn as_u16(self) -> u16 {
        match self {
            Self::Team(fault) => fault.as_u16(),
            Self::Action(fault) => fault.as_u16(),
            Self::Other(raw) => raw,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProtocolErrorFrame {
    pub code: ProtocolErrorCode,
    pub detail: ErrorDetail,
    pub frame_kind: u8,
    pub retry_after_ms: u32,
}

pub(crate) fn write_fault(
    w: &mut Writer<'_>,
    fault: &ProtocolErrorFrame,
) -> Result<(), ProtoError> {
    let detail = fault.detail.as_u16();
    if ErrorDetail::from_raw(fault.code, detail) != Ok(fault.detail) {
        return Err(ProtoError::InvalidErrorDetail(detail));
    }
    w.write_u8(fault.code.as_u8())?;
    w.write_u16(detail)?;
    w.write_u8(fault.frame_kind)?;
    w.write_u32(fault.retry_after_ms)
}

pub(crate) fn read_fault(r: &mut Reader<'_>) -> Result<ProtocolErrorFrame, ProtoError> {
    let code = ProtocolErrorCode::from_raw(r.read_u8()?)?;
    Ok(ProtocolErrorFrame {
        code,
        detail: ErrorDetail::from_raw(code, r.read_u16()?)?,
        frame_kind: r.read_u8()?,
        retry_after_ms: r.read_u32()?,
    })
}
