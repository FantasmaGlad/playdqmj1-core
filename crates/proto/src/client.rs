use crate::auth::{ClientAuth, MAX_AUTH_LEN, read_auth, write_auth};
use crate::codec::{Reader, Writer};
use crate::error::ProtoError;
use crate::identity::{ROOM_CODE_LEN, RoomCode};
use crate::matches::League;
use crate::orders::{OrderList, read_orders, write_orders};
use crate::team::{MAX_TEAM_LEN, Team, read_team, write_team};

pub const MAX_CLIENT_PAYLOAD: usize = if MAX_AUTH_LEN > MAX_ROOM_JOIN_LEN {
    MAX_AUTH_LEN
} else {
    MAX_ROOM_JOIN_LEN
};

const MAX_ROOM_JOIN_LEN: usize = ROOM_CODE_LEN + 1 + MAX_TEAM_LEN;

const AUTH: u8 = 0x01;
const QUEUE_JOIN: u8 = 0x02;
const QUEUE_LEAVE: u8 = 0x03;
const ROOM_CREATE: u8 = 0x04;
const ROOM_JOIN: u8 = 0x05;
const ROOM_LEAVE: u8 = 0x06;
const SUBMIT_ORDERS: u8 = 0x07;
const FORFEIT: u8 = 0x08;
const PING: u8 = 0x09;
const RESUME: u8 = 0x0A;
const REMATCH: u8 = 0x0B;

const PLAYER_ROLE: u8 = 1;
const SPECTATOR_ROLE: u8 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QueueJoin {
    pub league: League,
    pub team: Team,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RoomCreate {
    pub league: League,
    pub allow_spectators: bool,
    pub team: Team,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RoomJoin {
    pub code: RoomCode,
    pub team: Option<Team>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SubmitOrders {
    pub match_id: u64,
    pub turn: u16,
    pub orders: OrderList,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClientMessage {
    Auth(ClientAuth),
    QueueJoin(QueueJoin),
    QueueLeave,
    RoomCreate(RoomCreate),
    RoomJoin(RoomJoin),
    RoomLeave,
    SubmitOrders(SubmitOrders),
    Forfeit { match_id: u64 },
    Ping { seq: u32 },
    Resume { match_id: u64 },
    Rematch { match_id: u64 },
}

impl ClientMessage {
    pub const fn kind(&self) -> u8 {
        match self {
            Self::Auth(_) => AUTH,
            Self::QueueJoin(_) => QUEUE_JOIN,
            Self::QueueLeave => QUEUE_LEAVE,
            Self::RoomCreate(_) => ROOM_CREATE,
            Self::RoomJoin(_) => ROOM_JOIN,
            Self::RoomLeave => ROOM_LEAVE,
            Self::SubmitOrders(_) => SUBMIT_ORDERS,
            Self::Forfeit { .. } => FORFEIT,
            Self::Ping { .. } => PING,
            Self::Resume { .. } => RESUME,
            Self::Rematch { .. } => REMATCH,
        }
    }
}

pub(crate) fn write_client_body(
    w: &mut Writer<'_>,
    message: &ClientMessage,
) -> Result<(), ProtoError> {
    match message {
        ClientMessage::Auth(auth) => write_auth(w, auth),
        ClientMessage::QueueJoin(join) => {
            w.write_u8(join.league.as_u8())?;
            write_team(w, &join.team)
        }
        ClientMessage::RoomCreate(create) => {
            w.write_u8(create.league.as_u8())?;
            w.write_bool(create.allow_spectators)?;
            write_team(w, &create.team)
        }
        ClientMessage::RoomJoin(join) => write_room_join(w, join),
        ClientMessage::SubmitOrders(submit) => {
            w.write_u64(submit.match_id)?;
            w.write_u16(submit.turn)?;
            write_orders(w, &submit.orders)
        }
        ClientMessage::Forfeit { match_id }
        | ClientMessage::Resume { match_id }
        | ClientMessage::Rematch { match_id } => w.write_u64(*match_id),
        ClientMessage::Ping { seq } => w.write_u32(*seq),
        ClientMessage::QueueLeave | ClientMessage::RoomLeave => Ok(()),
    }
}

pub(crate) fn read_client_body(
    kind: u8,
    r: &mut Reader<'_>,
) -> Result<Option<ClientMessage>, ProtoError> {
    Ok(Some(match kind {
        AUTH => ClientMessage::Auth(read_auth(r)?),
        QUEUE_JOIN => ClientMessage::QueueJoin(QueueJoin {
            league: League::from_raw(r.read_u8()?)?,
            team: read_team(r)?,
        }),
        QUEUE_LEAVE => ClientMessage::QueueLeave,
        ROOM_CREATE => ClientMessage::RoomCreate(RoomCreate {
            league: League::from_raw(r.read_u8()?)?,
            allow_spectators: r.read_bool()?,
            team: read_team(r)?,
        }),
        ROOM_JOIN => ClientMessage::RoomJoin(read_room_join(r)?),
        ROOM_LEAVE => ClientMessage::RoomLeave,
        SUBMIT_ORDERS => ClientMessage::SubmitOrders(SubmitOrders {
            match_id: r.read_u64()?,
            turn: r.read_u16()?,
            orders: read_orders(r)?,
        }),
        FORFEIT => ClientMessage::Forfeit {
            match_id: r.read_u64()?,
        },
        PING => ClientMessage::Ping { seq: r.read_u32()? },
        RESUME => ClientMessage::Resume {
            match_id: r.read_u64()?,
        },
        REMATCH => ClientMessage::Rematch {
            match_id: r.read_u64()?,
        },
        _ => return Ok(None),
    }))
}

fn write_room_join(w: &mut Writer<'_>, join: &RoomJoin) -> Result<(), ProtoError> {
    w.write_slice(join.code.as_bytes())?;
    match &join.team {
        Some(team) => {
            w.write_u8(PLAYER_ROLE)?;
            write_team(w, team)
        }
        None => w.write_u8(SPECTATOR_ROLE),
    }
}

fn read_room_join(r: &mut Reader<'_>) -> Result<RoomJoin, ProtoError> {
    let code = RoomCode::parse(r.read_array()?)?;
    let team = match r.read_u8()? {
        PLAYER_ROLE => Some(read_team(r)?),
        SPECTATOR_ROLE => None,
        role => return Err(ProtoError::InvalidRoomRole(role)),
    };
    Ok(RoomJoin { code, team })
}
