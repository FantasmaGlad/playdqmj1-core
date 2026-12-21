use crate::codec::{Reader, Writer};
use crate::error::ProtoError;
use crate::frame_client::{read_client_body, write_client_body};
use crate::frame_server::{read_server_body, write_server_body};
use crate::identity::Nickname;
use crate::types::{
    AuthAccepted, ClientAuth, MatchEnded, MatchStarted, ProtocolErrorFrame, QueueJoin, QueueStatus,
    RoomCreate, RoomCreated, RoomJoin, ServerHello, SubmitTurnOrders, TurnResolved,
};

pub const PROTO_MAGIC: [u8; 4] = *b"DQMP";
pub const PROTO_VERSION: u8 = 1;
pub const FRAME_HEADER_LEN: usize = 8;
pub const MAX_FRAME_PAYLOAD: usize = 2_048;
pub const MAX_FRAME_LEN: usize = FRAME_HEADER_LEN + MAX_FRAME_PAYLOAD;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClientMessage {
    Auth(ClientAuth),
    QueueJoin(QueueJoin),
    QueueLeave,
    RoomCreate(RoomCreate),
    RoomJoin(RoomJoin),
    RoomLeave,
    SubmitTurnOrders(SubmitTurnOrders),
    Forfeit { match_id: u64 },
    Ping { seq: u32 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ServerMessage {
    Hello(ServerHello),
    AuthAccepted(AuthAccepted),
    Error(ProtocolErrorFrame),
    QueueStatus(QueueStatus),
    RoomCreated(RoomCreated),
    MatchStarted(MatchStarted),
    TurnResolved(TurnResolved),
    MatchEnded(MatchEnded),
    Pong { seq: u32 },
}

pub fn encode_client_frame(msg: &ClientMessage, out: &mut [u8]) -> Result<usize, ProtoError> {
    encode_with(out, |w| write_client_body(msg, w))
}

pub fn decode_client_frame(data: &[u8]) -> Result<ClientMessage, ProtoError> {
    let (kind, body) = parse_header(data)?;
    let mut r = Reader::new(body);
    let msg = read_client_body(kind, &mut r)?;
    r.finish()?;
    Ok(msg)
}

pub fn encode_server_frame(msg: &ServerMessage, out: &mut [u8]) -> Result<usize, ProtoError> {
    encode_with(out, |w| write_server_body(msg, w))
}

pub fn decode_server_frame(data: &[u8]) -> Result<ServerMessage, ProtoError> {
    let (kind, body) = parse_header(data)?;
    let mut r = Reader::new(body);
    let msg = read_server_body(kind, &mut r)?;
    r.finish()?;
    Ok(msg)
}

fn encode_with<F>(out: &mut [u8], write_body: F) -> Result<usize, ProtoError>
where
    F: FnOnce(&mut Writer<'_>) -> Result<u8, ProtoError>,
{
    if out.len() < FRAME_HEADER_LEN {
        return Err(ProtoError::BufferTooSmall {
            required: FRAME_HEADER_LEN,
            available: out.len(),
        });
    }
    let body_cap = out
        .len()
        .saturating_sub(FRAME_HEADER_LEN)
        .min(MAX_FRAME_PAYLOAD);
    let mut w = Writer::new(&mut out[FRAME_HEADER_LEN..FRAME_HEADER_LEN + body_cap]);
    let kind = write_body(&mut w)?;
    let body_len = w.written();
    write_header(out, kind, body_len)?;
    Ok(FRAME_HEADER_LEN + body_len)
}

fn write_header(out: &mut [u8], kind: u8, payload_len: usize) -> Result<(), ProtoError> {
    let len_u16 = u16::try_from(payload_len).map_err(|_| ProtoError::PayloadTooLarge {
        size: payload_len,
        max: MAX_FRAME_PAYLOAD,
    })?;
    out[0..4].copy_from_slice(&PROTO_MAGIC);
    out[4] = PROTO_VERSION;
    out[5] = kind;
    out[6..8].copy_from_slice(&len_u16.to_le_bytes());
    Ok(())
}

fn parse_header(data: &[u8]) -> Result<(u8, &[u8]), ProtoError> {
    if data.len() < FRAME_HEADER_LEN {
        return Err(ProtoError::Truncated {
            expected: FRAME_HEADER_LEN,
            actual: data.len(),
        });
    }
    let magic = [data[0], data[1], data[2], data[3]];
    if magic != PROTO_MAGIC {
        return Err(ProtoError::InvalidMagic {
            expected: PROTO_MAGIC,
            actual: magic,
        });
    }
    let version = data[4];
    if version != PROTO_VERSION {
        return Err(ProtoError::UnsupportedVersion {
            expected: PROTO_VERSION,
            actual: version,
        });
    }
    let kind = data[5];
    let declared = usize::from(u16::from_le_bytes([data[6], data[7]]));
    if declared > MAX_FRAME_PAYLOAD {
        return Err(ProtoError::PayloadTooLarge {
            size: declared,
            max: MAX_FRAME_PAYLOAD,
        });
    }
    let body = &data[FRAME_HEADER_LEN..];
    if body.len() != declared {
        return Err(ProtoError::LengthMismatch {
            declared,
            actual: body.len(),
        });
    }
    Ok((kind, body))
}

pub(crate) fn write_nickname(w: &mut Writer<'_>, nick: &Nickname) -> Result<(), ProtoError> {
    let bytes = nick.as_bytes();
    let len = u8::try_from(bytes.len()).map_err(|_| ProtoError::InvalidNickname)?;
    w.write_u8(len)?;
    w.write_slice(bytes)
}

pub(crate) fn read_nickname(r: &mut Reader<'_>) -> Result<Nickname, ProtoError> {
    let len = usize::from(r.read_u8()?);
    let raw = r.read_slice(len)?;
    Nickname::parse(raw)
}
