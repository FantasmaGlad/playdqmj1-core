use crate::auth::{Version, read_version, write_version};
use crate::board::MAX_BOARD_LEN;
use crate::codec::{Reader, Writer};
use crate::coded::coded_enum;
use crate::error::ProtoError;
use crate::events::MAX_EVENTS_LEN;
use crate::fault::{ProtocolErrorFrame, read_fault, write_fault};
use crate::identity::{ALG_MASK_ED25519, CHALLENGE_NONCE_LEN, MAX_POW_DIFFICULTY, RoomCode};
use crate::matches::{
    League, MatchEnded, MatchStarted, OpponentStatus, TurnResolved, read_match_ended,
    read_match_started, read_opponent_status, read_turn_resolved, write_match_ended,
    write_match_started, write_opponent_status, write_turn_resolved,
};
use crate::seed::{SEED_LEN, TURN_DIGEST_LEN};

pub const MAX_SERVER_PAYLOAD: usize = 8 + 2 + TURN_DIGEST_LEN + 8 + MAX_BOARD_LEN + MAX_EVENTS_LEN;
pub const RULES_DIGEST_LEN: usize = 32;
pub const MAX_ROOM_PLAYERS: u8 = 2;

const HELLO: u8 = 0x41;
const AUTH_ACCEPTED: u8 = 0x42;
const ERROR: u8 = 0x43;
const QUEUE_STATUS: u8 = 0x44;
const ROOM_CREATED: u8 = 0x45;
const MATCH_STARTED: u8 = 0x46;
const ORDERS_ACCEPTED: u8 = 0x47;
const TURN_RESOLVED: u8 = 0x48;
const MATCH_ENDED: u8 = 0x49;
const PONG: u8 = 0x4A;
const OPPONENT_STATUS: u8 = 0xCB;
const ROOM_STATUS: u8 = 0xCC;
const NOTICE: u8 = 0xCD;
const REMATCH_OFFERED: u8 = 0xCE;
const SEED_PUBLISHED: u8 = 0xCF;

coded_enum! {
    NoticeKind: u8, as_u8, InvalidNotice {
        ScheduledShutdown = 1,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ServerHello {
    pub challenge_nonce: [u8; CHALLENGE_NONCE_LEN],
    pub rules_digest: [u8; RULES_DIGEST_LEN],
    pub server_time_ms: u64,
    pub expires_at_ms: u64,
    pub pow_difficulty: u8,
    pub supported_alg_mask: u8,
    pub server_version: Version,
    pub capabilities: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AuthAccepted {
    pub session_id: u64,
    pub server_time_ms: u64,
    pub resumable_match: Option<u64>,
    pub turn_duration_ms: u32,
    pub resume_window_ms: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QueueStatus {
    pub league: League,
    pub waiting_count: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RoomCreated {
    pub code: RoomCode,
    pub league: League,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RoomStatus {
    pub players: u8,
    pub spectators: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Notice {
    pub kind: NoticeKind,
    pub at_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServerMessage<'a> {
    Hello(ServerHello),
    AuthAccepted(AuthAccepted),
    Error(ProtocolErrorFrame),
    QueueStatus(QueueStatus),
    RoomCreated(RoomCreated),
    MatchStarted(MatchStarted),
    OrdersAccepted { match_id: u64, turn: u16 },
    TurnResolved(TurnResolved<'a>),
    MatchEnded(MatchEnded),
    Pong { seq: u32, server_time_ms: u64 },
    OpponentStatus(OpponentStatus),
    RoomStatus(RoomStatus),
    Notice(Notice),
    RematchOffered { match_id: u64 },
    SeedPublished { match_id: u64, seed: [u8; SEED_LEN] },
}

impl ServerMessage<'_> {
    pub const fn kind(&self) -> u8 {
        match self {
            Self::Hello(_) => HELLO,
            Self::AuthAccepted(_) => AUTH_ACCEPTED,
            Self::Error(_) => ERROR,
            Self::QueueStatus(_) => QUEUE_STATUS,
            Self::RoomCreated(_) => ROOM_CREATED,
            Self::MatchStarted(_) => MATCH_STARTED,
            Self::OrdersAccepted { .. } => ORDERS_ACCEPTED,
            Self::TurnResolved(_) => TURN_RESOLVED,
            Self::MatchEnded(_) => MATCH_ENDED,
            Self::Pong { .. } => PONG,
            Self::OpponentStatus(_) => OPPONENT_STATUS,
            Self::RoomStatus(_) => ROOM_STATUS,
            Self::Notice(_) => NOTICE,
            Self::RematchOffered { .. } => REMATCH_OFFERED,
            Self::SeedPublished { .. } => SEED_PUBLISHED,
        }
    }
}

pub(crate) fn write_server_body(
    w: &mut Writer<'_>,
    message: &ServerMessage<'_>,
) -> Result<(), ProtoError> {
    match message {
        ServerMessage::Hello(hello) => write_hello(w, hello),
        ServerMessage::AuthAccepted(accepted) => write_auth_accepted(w, accepted),
        ServerMessage::Error(fault) => write_fault(w, fault),
        ServerMessage::QueueStatus(status) => {
            w.write_u8(status.league.as_u8())?;
            w.write_u32(status.waiting_count)
        }
        ServerMessage::RoomCreated(created) => {
            w.write_slice(created.code.as_bytes())?;
            w.write_u8(created.league.as_u8())
        }
        ServerMessage::MatchStarted(started) => write_match_started(w, started),
        ServerMessage::OrdersAccepted { match_id, turn } => {
            w.write_u64(*match_id)?;
            w.write_u16(*turn)
        }
        ServerMessage::TurnResolved(resolved) => write_turn_resolved(w, resolved),
        ServerMessage::MatchEnded(ended) => write_match_ended(w, ended),
        ServerMessage::Pong {
            seq,
            server_time_ms,
        } => {
            w.write_u32(*seq)?;
            w.write_u64(*server_time_ms)
        }
        ServerMessage::OpponentStatus(status) => write_opponent_status(w, status),
        ServerMessage::RoomStatus(status) => {
            w.write_u8(check_players(status.players)?)?;
            w.write_u16(status.spectators)
        }
        ServerMessage::Notice(notice) => {
            w.write_u8(notice.kind.as_u8())?;
            w.write_u64(notice.at_ms)
        }
        ServerMessage::RematchOffered { match_id } => w.write_u64(*match_id),
        ServerMessage::SeedPublished { match_id, seed } => {
            w.write_u64(*match_id)?;
            w.write_slice(seed)
        }
    }
}

pub(crate) fn read_server_body<'a>(
    kind: u8,
    r: &mut Reader<'a>,
) -> Result<Option<ServerMessage<'a>>, ProtoError> {
    Ok(Some(match kind {
        HELLO => ServerMessage::Hello(read_hello(r)?),
        AUTH_ACCEPTED => ServerMessage::AuthAccepted(read_auth_accepted(r)?),
        ERROR => ServerMessage::Error(read_fault(r)?),
        QUEUE_STATUS => ServerMessage::QueueStatus(QueueStatus {
            league: League::from_raw(r.read_u8()?)?,
            waiting_count: r.read_u32()?,
        }),
        ROOM_CREATED => ServerMessage::RoomCreated(RoomCreated {
            code: RoomCode::parse(r.read_array()?)?,
            league: League::from_raw(r.read_u8()?)?,
        }),
        MATCH_STARTED => ServerMessage::MatchStarted(read_match_started(r)?),
        ORDERS_ACCEPTED => ServerMessage::OrdersAccepted {
            match_id: r.read_u64()?,
            turn: r.read_u16()?,
        },
        TURN_RESOLVED => ServerMessage::TurnResolved(read_turn_resolved(r)?),
        MATCH_ENDED => ServerMessage::MatchEnded(read_match_ended(r)?),
        PONG => ServerMessage::Pong {
            seq: r.read_u32()?,
            server_time_ms: r.read_u64()?,
        },
        OPPONENT_STATUS => {
            return Ok(read_opponent_status(r)?.map(ServerMessage::OpponentStatus));
        }
        ROOM_STATUS => ServerMessage::RoomStatus(RoomStatus {
            players: check_players(r.read_u8()?)?,
            spectators: r.read_u16()?,
        }),
        NOTICE => return Ok(read_notice(r)?.map(ServerMessage::Notice)),
        REMATCH_OFFERED => ServerMessage::RematchOffered {
            match_id: r.read_u64()?,
        },
        SEED_PUBLISHED => ServerMessage::SeedPublished {
            match_id: r.read_u64()?,
            seed: r.read_array()?,
        },
        _ => return Ok(None),
    }))
}

fn read_notice(r: &mut Reader<'_>) -> Result<Option<Notice>, ProtoError> {
    let Ok(kind) = NoticeKind::from_raw(r.read_u8()?) else {
        return Ok(None);
    };
    Ok(Some(Notice {
        kind,
        at_ms: r.read_u64()?,
    }))
}

const fn check_players(players: u8) -> Result<u8, ProtoError> {
    if players <= MAX_ROOM_PLAYERS {
        Ok(players)
    } else {
        Err(ProtoError::InvalidRoomStatus(players))
    }
}

const fn check_difficulty(difficulty: u8) -> Result<u8, ProtoError> {
    if difficulty <= MAX_POW_DIFFICULTY {
        Ok(difficulty)
    } else {
        Err(ProtoError::InvalidPowDifficulty(difficulty))
    }
}

const fn check_offered_algorithms(mask: u8) -> Result<u8, ProtoError> {
    if mask == ALG_MASK_ED25519 {
        Ok(mask)
    } else {
        Err(ProtoError::InvalidAlgMask(mask))
    }
}

const fn check_known_algorithm(mask: u8) -> Result<u8, ProtoError> {
    if mask & ALG_MASK_ED25519 != 0 {
        Ok(mask)
    } else {
        Err(ProtoError::InvalidAlgMask(mask))
    }
}

fn write_hello(w: &mut Writer<'_>, hello: &ServerHello) -> Result<(), ProtoError> {
    w.write_slice(&hello.challenge_nonce)?;
    w.write_slice(&hello.rules_digest)?;
    w.write_u64(hello.server_time_ms)?;
    w.write_u64(hello.expires_at_ms)?;
    w.write_u8(check_difficulty(hello.pow_difficulty)?)?;
    w.write_u8(check_offered_algorithms(hello.supported_alg_mask)?)?;
    write_version(w, hello.server_version)?;
    w.write_u32(hello.capabilities)
}

fn read_hello(r: &mut Reader<'_>) -> Result<ServerHello, ProtoError> {
    Ok(ServerHello {
        challenge_nonce: r.read_array()?,
        rules_digest: r.read_array()?,
        server_time_ms: r.read_u64()?,
        expires_at_ms: r.read_u64()?,
        pow_difficulty: check_difficulty(r.read_u8()?)?,
        supported_alg_mask: check_known_algorithm(r.read_u8()?)?,
        server_version: read_version(r)?,
        capabilities: r.read_u32()?,
    })
}

fn write_auth_accepted(w: &mut Writer<'_>, accepted: &AuthAccepted) -> Result<(), ProtoError> {
    w.write_u64(accepted.session_id)?;
    w.write_u64(accepted.server_time_ms)?;
    w.write_bool(accepted.resumable_match.is_some())?;
    if let Some(match_id) = accepted.resumable_match {
        w.write_u64(match_id)?;
    }
    w.write_u32(accepted.turn_duration_ms)?;
    w.write_u32(accepted.resume_window_ms)
}

fn read_auth_accepted(r: &mut Reader<'_>) -> Result<AuthAccepted, ProtoError> {
    Ok(AuthAccepted {
        session_id: r.read_u64()?,
        server_time_ms: r.read_u64()?,
        resumable_match: if r.read_bool()? {
            Some(r.read_u64()?)
        } else {
            None
        },
        turn_duration_ms: r.read_u32()?,
        resume_window_ms: r.read_u32()?,
    })
}
