use playdqmj1_sim::{
    ActionKind, BattleState, Combatant, CombatantFlags, EventBuffer, RESISTANCE_COUNT, SlotAction,
    TurnSummary,
};

use crate::error::ProtoError;
use crate::identity::{
    CHALLENGE_NONCE_LEN, CLIENT_NONCE_LEN, KeyId, Nickname, PUBLIC_KEY_LEN, RoomCode,
    SIGNATURE_LEN, SignatureAlgorithm,
};

pub const MAX_TEAM_SIZE: usize = 3;
pub const MAX_STAT_VALUE: u16 = 9_999;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum League {
    Vanilla = 1,
    Untested = 2,
}

impl League {
    pub const fn from_raw(raw: u8) -> Result<Self, ProtoError> {
        match raw {
            1 => Ok(Self::Vanilla),
            2 => Ok(Self::Untested),
            _ => Err(ProtoError::InvalidLeague(raw)),
        }
    }

    pub const fn as_u8(self) -> u8 {
        self as u8
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum RoomRole {
    Player = 1,
    Spectator = 2,
}

impl RoomRole {
    pub const fn from_raw(raw: u8) -> Result<Self, ProtoError> {
        match raw {
            1 => Ok(Self::Player),
            2 => Ok(Self::Spectator),
            _ => Err(ProtoError::InvalidRoomRole(raw)),
        }
    }

    pub const fn as_u8(self) -> u8 {
        self as u8
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum MatchEndReason {
    Knockout = 1,
    Forfeit = 2,
    Timeout = 3,
    Disconnect = 4,
    TurnLimit = 5,
}

impl MatchEndReason {
    pub const fn from_raw(raw: u8) -> Result<Self, ProtoError> {
        match raw {
            1 => Ok(Self::Knockout),
            2 => Ok(Self::Forfeit),
            3 => Ok(Self::Timeout),
            4 => Ok(Self::Disconnect),
            5 => Ok(Self::TurnLimit),
            _ => Err(ProtoError::InvalidMatchEndReason(raw)),
        }
    }

    pub const fn as_u8(self) -> u8 {
        self as u8
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum ProtocolErrorCode {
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
}

impl ProtocolErrorCode {
    pub const fn from_raw(raw: u8) -> Result<Self, ProtoError> {
        match raw {
            1 => Ok(Self::MalformedFrame),
            2 => Ok(Self::UnsupportedVersion),
            3 => Ok(Self::AuthFailed),
            4 => Ok(Self::RateLimited),
            5 => Ok(Self::InvalidTeam),
            6 => Ok(Self::RoomNotFound),
            7 => Ok(Self::RoomFull),
            8 => Ok(Self::NotInMatch),
            9 => Ok(Self::InvalidTurn),
            10 => Ok(Self::InvalidAction),
            11 => Ok(Self::InternalError),
            _ => Err(ProtoError::InvalidErrorCode(raw)),
        }
    }

    pub const fn as_u8(self) -> u8 {
        self as u8
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TeamMonster {
    pub species_id: u16,
    pub level: u8,
    pub max_hp: u16,
    pub max_mp: u16,
    pub attack: u16,
    pub defense: u16,
    pub agility: u16,
    pub wisdom: u16,
    pub resistances: [u8; RESISTANCE_COUNT],
    pub evasion_tier: u8,
    pub crit_denom: u8,
}

impl Default for TeamMonster {
    fn default() -> Self {
        Self {
            species_id: 1,
            level: 1,
            max_hp: 10,
            max_mp: 0,
            attack: 10,
            defense: 10,
            agility: 10,
            wisdom: 10,
            resistances: [1; RESISTANCE_COUNT],
            evasion_tier: 0,
            crit_denom: 32,
        }
    }
}

impl TeamMonster {
    pub fn validate_bounds(&self, index: u8) -> Result<(), ProtoError> {
        let valid_crit = matches!(self.crit_denom, 21 | 25 | 32);
        let valid_stats = self.level >= 1
            && self.level <= 99
            && self.max_hp >= 1
            && self.max_hp <= MAX_STAT_VALUE
            && self.max_mp <= MAX_STAT_VALUE
            && self.attack <= MAX_STAT_VALUE
            && self.defense <= MAX_STAT_VALUE
            && self.agility <= MAX_STAT_VALUE
            && self.wisdom <= MAX_STAT_VALUE
            && self.evasion_tier <= 2
            && valid_crit
            && self.resistances.iter().all(|&r| r <= 7);
        if !valid_stats {
            return Err(ProtoError::InvalidCombatant { index });
        }
        Ok(())
    }

    pub fn to_combatant(&self, side: u8) -> Combatant {
        Combatant {
            flags: CombatantFlags::new(CombatantFlags::ACTIVE),
            side,
            species_id: self.species_id,
            level: self.level,
            hp: self.max_hp,
            max_hp: self.max_hp,
            initial_hp: self.max_hp,
            mp: self.max_mp,
            max_mp: self.max_mp,
            attack: self.attack,
            defense: self.defense,
            agility: self.agility,
            wisdom: self.wisdom,
            resistances: self.resistances,
            evasion_tier: self.evasion_tier,
            crit_denom: self.crit_denom,
            ..Combatant::default()
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BattleTeamSnapshot {
    pub count: u8,
    pub members: [TeamMonster; MAX_TEAM_SIZE],
}

impl BattleTeamSnapshot {
    pub fn new(slice: &[TeamMonster]) -> Result<Self, ProtoError> {
        if slice.is_empty() || slice.len() > MAX_TEAM_SIZE {
            return Err(ProtoError::InvalidTeamSize {
                count: u8::try_from(slice.len()).unwrap_or(u8::MAX),
                max: MAX_TEAM_SIZE,
            });
        }
        let mut members = [TeamMonster::default(); MAX_TEAM_SIZE];
        for (idx, monster) in slice.iter().enumerate() {
            monster.validate_bounds(u8::try_from(idx).unwrap_or(0))?;
            members[idx] = *monster;
        }
        Ok(Self {
            count: u8::try_from(slice.len()).unwrap_or(0),
            members,
        })
    }

    pub fn members(&self) -> &[TeamMonster] {
        let len = usize::from(self.count).min(MAX_TEAM_SIZE);
        &self.members[..len]
    }

    pub fn validate_bounds(&self) -> Result<(), ProtoError> {
        let count = usize::from(self.count);
        if count == 0 || count > MAX_TEAM_SIZE {
            return Err(ProtoError::InvalidTeamSize {
                count: self.count,
                max: MAX_TEAM_SIZE,
            });
        }
        for (idx, monster) in self.members.iter().enumerate().take(count) {
            monster.validate_bounds(u8::try_from(idx).unwrap_or(0))?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClientAction {
    pub actor: u8,
    pub target: u8,
    pub kind: ActionKind,
}

impl Default for ClientAction {
    fn default() -> Self {
        Self {
            actor: 0,
            target: 0,
            kind: ActionKind::Attack,
        }
    }
}

impl ClientAction {
    pub const fn to_slot_action(self) -> SlotAction {
        SlotAction {
            actor: self.actor,
            target: self.target,
            kind: self.kind,
            critical: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ServerHello {
    pub challenge_nonce: [u8; CHALLENGE_NONCE_LEN],
    pub rules_digest: [u8; 32],
    pub server_time_s: u64,
    pub expires_at_s: u64,
    pub pow_difficulty: u8,
    pub supported_alg_mask: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClientAuth {
    pub alg: SignatureAlgorithm,
    pub key_id: KeyId,
    pub public_key: [u8; PUBLIC_KEY_LEN],
    pub client_nonce: [u8; CLIENT_NONCE_LEN],
    pub pow_nonce: u64,
    pub nickname: Nickname,
    pub signature: [u8; SIGNATURE_LEN],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AuthAccepted {
    pub session_id: u64,
    pub server_time_s: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProtocolErrorFrame {
    pub code: ProtocolErrorCode,
    pub detail_code: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QueueJoin {
    pub league: League,
    pub team: BattleTeamSnapshot,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QueueStatus {
    pub league: League,
    pub waiting_count: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RoomCreate {
    pub league: League,
    pub allow_spectators: bool,
    pub team: BattleTeamSnapshot,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RoomCreated {
    pub code: RoomCode,
    pub league: League,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RoomJoin {
    pub code: RoomCode,
    pub role: RoomRole,
    pub team: Option<BattleTeamSnapshot>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MatchStarted {
    pub match_id: u64,
    pub league: League,
    pub your_side: u8,
    pub opponent_nick: Nickname,
    pub initial_state: BattleState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SubmitTurnOrders {
    pub match_id: u64,
    pub turn: u16,
    pub count: u8,
    pub actions: [ClientAction; MAX_TEAM_SIZE],
}

impl SubmitTurnOrders {
    pub fn actions(&self) -> &[ClientAction] {
        let len = usize::from(self.count).min(MAX_TEAM_SIZE);
        &self.actions[..len]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TurnResolved {
    pub match_id: u64,
    pub summary: TurnSummary,
    pub events: EventBuffer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MatchEnded {
    pub match_id: u64,
    pub winner_side: u8,
    pub reason: MatchEndReason,
    pub rating_delta_p0: i16,
    pub rating_delta_p1: i16,
}
