use crate::codec::{Reader, Writer};
use crate::codec_sim::{read_client_action, read_team, write_client_action, write_team};
use crate::error::ProtoError;
use crate::frame::{ClientMessage, read_nickname, write_nickname};
use crate::identity::{
    CLIENT_NONCE_LEN, KEY_ID_LEN, KeyId, PUBLIC_KEY_LEN, ROOM_CODE_LEN, RoomCode, SIGNATURE_LEN,
    SignatureAlgorithm,
};
use crate::types::{
    ClientAction, ClientAuth, League, MAX_TEAM_SIZE, QueueJoin, RoomCreate, RoomJoin, RoomRole,
    SubmitTurnOrders,
};

const KIND_CLIENT_AUTH: u8 = 0x01;
const KIND_QUEUE_JOIN: u8 = 0x02;
const KIND_QUEUE_LEAVE: u8 = 0x03;
const KIND_ROOM_CREATE: u8 = 0x04;
const KIND_ROOM_JOIN: u8 = 0x05;
const KIND_ROOM_LEAVE: u8 = 0x06;
const KIND_SUBMIT_ORDERS: u8 = 0x07;
const KIND_FORFEIT: u8 = 0x08;
const KIND_CLIENT_PING: u8 = 0x09;

pub(crate) fn write_client_body(msg: &ClientMessage, w: &mut Writer<'_>) -> Result<u8, ProtoError> {
    match msg {
        ClientMessage::Auth(auth) => write_auth(auth, w).map(|()| KIND_CLIENT_AUTH),
        ClientMessage::QueueJoin(q) => {
            w.write_u8(q.league.as_u8())?;
            write_team(w, &q.team)?;
            Ok(KIND_QUEUE_JOIN)
        }
        ClientMessage::QueueLeave => Ok(KIND_QUEUE_LEAVE),
        ClientMessage::RoomCreate(c) => {
            w.write_u8(c.league.as_u8())?;
            w.write_bool(c.allow_spectators)?;
            write_team(w, &c.team)?;
            Ok(KIND_ROOM_CREATE)
        }
        ClientMessage::RoomJoin(j) => write_room_join(j, w).map(|()| KIND_ROOM_JOIN),
        ClientMessage::RoomLeave => Ok(KIND_ROOM_LEAVE),
        ClientMessage::SubmitTurnOrders(orders) => {
            write_submit_orders(orders, w).map(|()| KIND_SUBMIT_ORDERS)
        }
        ClientMessage::Forfeit { match_id } => w.write_u64(*match_id).map(|()| KIND_FORFEIT),
        ClientMessage::Ping { seq } => w.write_u32(*seq).map(|()| KIND_CLIENT_PING),
    }
}

pub(crate) fn read_client_body(kind: u8, r: &mut Reader<'_>) -> Result<ClientMessage, ProtoError> {
    match kind {
        KIND_CLIENT_AUTH => read_auth(r).map(ClientMessage::Auth),
        KIND_QUEUE_JOIN => Ok(ClientMessage::QueueJoin(QueueJoin {
            league: League::from_raw(r.read_u8()?)?,
            team: read_team(r)?,
        })),
        KIND_QUEUE_LEAVE => Ok(ClientMessage::QueueLeave),
        KIND_ROOM_CREATE => Ok(ClientMessage::RoomCreate(RoomCreate {
            league: League::from_raw(r.read_u8()?)?,
            allow_spectators: r.read_bool()?,
            team: read_team(r)?,
        })),
        KIND_ROOM_JOIN => read_room_join(r).map(ClientMessage::RoomJoin),
        KIND_ROOM_LEAVE => Ok(ClientMessage::RoomLeave),
        KIND_SUBMIT_ORDERS => read_submit_orders(r).map(ClientMessage::SubmitTurnOrders),
        KIND_FORFEIT => Ok(ClientMessage::Forfeit {
            match_id: r.read_u64()?,
        }),
        KIND_CLIENT_PING => Ok(ClientMessage::Ping { seq: r.read_u32()? }),
        _ => Err(ProtoError::UnknownFrameKind(kind)),
    }
}

fn write_auth(auth: &ClientAuth, w: &mut Writer<'_>) -> Result<(), ProtoError> {
    w.write_u8(auth.alg.as_u8())?;
    w.write_slice(auth.key_id.as_bytes())?;
    w.write_slice(&auth.public_key)?;
    w.write_slice(&auth.client_nonce)?;
    w.write_u64(auth.pow_nonce)?;
    write_nickname(w, &auth.nickname)?;
    w.write_slice(&auth.signature)
}

fn read_auth(r: &mut Reader<'_>) -> Result<ClientAuth, ProtoError> {
    Ok(ClientAuth {
        alg: SignatureAlgorithm::from_raw(r.read_u8()?)?,
        key_id: KeyId(r.read_array::<KEY_ID_LEN>()?),
        public_key: r.read_array::<PUBLIC_KEY_LEN>()?,
        client_nonce: r.read_array::<CLIENT_NONCE_LEN>()?,
        pow_nonce: r.read_u64()?,
        nickname: read_nickname(r)?,
        signature: r.read_array::<SIGNATURE_LEN>()?,
    })
}

fn write_room_join(j: &RoomJoin, w: &mut Writer<'_>) -> Result<(), ProtoError> {
    match (j.role, &j.team) {
        (RoomRole::Player, Some(team)) => {
            team.validate_bounds()?;
            w.write_slice(j.code.as_bytes())?;
            w.write_u8(j.role.as_u8())?;
            write_team(w, team)
        }
        (RoomRole::Spectator, None) => {
            w.write_slice(j.code.as_bytes())?;
            w.write_u8(j.role.as_u8())
        }
        (RoomRole::Spectator, Some(team)) => Err(ProtoError::InvalidTeamSize {
            count: team.count,
            max: 0,
        }),
        (RoomRole::Player, None) => Err(ProtoError::InvalidTeamSize {
            count: 0,
            max: MAX_TEAM_SIZE,
        }),
    }
}

fn read_room_join(r: &mut Reader<'_>) -> Result<RoomJoin, ProtoError> {
    let code = RoomCode::parse(r.read_array::<ROOM_CODE_LEN>()?)?;
    let role = RoomRole::from_raw(r.read_u8()?)?;
    let team = match role {
        RoomRole::Player => Some(read_team(r)?),
        RoomRole::Spectator => None,
    };
    Ok(RoomJoin { code, role, team })
}

fn write_submit_orders(orders: &SubmitTurnOrders, w: &mut Writer<'_>) -> Result<(), ProtoError> {
    let count = usize::from(orders.count);
    if count == 0 || count > MAX_TEAM_SIZE {
        return Err(ProtoError::InvalidActionCount {
            count: orders.count,
            max: MAX_TEAM_SIZE,
        });
    }
    w.write_u64(orders.match_id)?;
    w.write_u16(orders.turn)?;
    w.write_u8(orders.count)?;
    for act in orders.actions() {
        write_client_action(w, act)?;
    }
    Ok(())
}

fn read_submit_orders(r: &mut Reader<'_>) -> Result<SubmitTurnOrders, ProtoError> {
    let match_id = r.read_u64()?;
    let turn = r.read_u16()?;
    let count = r.read_u8()?;
    let count_usize = usize::from(count);
    if count_usize == 0 || count_usize > MAX_TEAM_SIZE {
        return Err(ProtoError::InvalidActionCount {
            count,
            max: MAX_TEAM_SIZE,
        });
    }
    let mut actions = [ClientAction::default(); MAX_TEAM_SIZE];
    for slot in actions.iter_mut().take(count_usize) {
        *slot = read_client_action(r)?;
    }
    Ok(SubmitTurnOrders {
        match_id,
        turn,
        count,
        actions,
    })
}
