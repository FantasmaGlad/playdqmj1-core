use crate::codec::{Reader, Writer};
use crate::codec_events::{read_events, read_turn_summary, write_events, write_turn_summary};
use crate::codec_sim::{read_battle_state, write_battle_state};
use crate::error::ProtoError;
use crate::frame::{ServerMessage, read_nickname, write_nickname};
use crate::identity::{
    ALG_MASK_ED25519, CHALLENGE_NONCE_LEN, MAX_POW_DIFFICULTY, ROOM_CODE_LEN, RoomCode,
};
use crate::types::{
    AuthAccepted, League, MatchEndReason, MatchEnded, MatchStarted, ProtocolErrorCode,
    ProtocolErrorFrame, QueueStatus, RoomCreated, ServerHello, TurnResolved,
};

const KIND_SERVER_HELLO: u8 = 0x81;
const KIND_AUTH_ACCEPTED: u8 = 0x82;
const KIND_PROTOCOL_ERROR: u8 = 0x83;
const KIND_QUEUE_STATUS: u8 = 0x84;
const KIND_ROOM_CREATED: u8 = 0x85;
const KIND_MATCH_STARTED: u8 = 0x86;
const KIND_TURN_RESOLVED: u8 = 0x87;
const KIND_MATCH_ENDED: u8 = 0x88;
const KIND_SERVER_PONG: u8 = 0x89;

pub(crate) fn write_server_body(msg: &ServerMessage, w: &mut Writer<'_>) -> Result<u8, ProtoError> {
    match msg {
        ServerMessage::Hello(h) => write_hello(h, w).map(|()| KIND_SERVER_HELLO),
        ServerMessage::AuthAccepted(a) => {
            w.write_u64(a.session_id)?;
            w.write_u64(a.server_time_s)?;
            Ok(KIND_AUTH_ACCEPTED)
        }
        ServerMessage::Error(e) => {
            w.write_u8(e.code.as_u8())?;
            w.write_u16(e.detail_code)?;
            Ok(KIND_PROTOCOL_ERROR)
        }
        ServerMessage::QueueStatus(s) => {
            w.write_u8(s.league.as_u8())?;
            w.write_u32(s.waiting_count)?;
            Ok(KIND_QUEUE_STATUS)
        }
        ServerMessage::RoomCreated(c) => {
            w.write_slice(c.code.as_bytes())?;
            w.write_u8(c.league.as_u8())?;
            Ok(KIND_ROOM_CREATED)
        }
        ServerMessage::MatchStarted(m) => write_match_started(m, w).map(|()| KIND_MATCH_STARTED),
        ServerMessage::TurnResolved(t) => write_turn_resolved(t, w).map(|()| KIND_TURN_RESOLVED),
        ServerMessage::MatchEnded(e) => write_match_ended(e, w).map(|()| KIND_MATCH_ENDED),
        ServerMessage::Pong { seq } => w.write_u32(*seq).map(|()| KIND_SERVER_PONG),
    }
}

pub(crate) fn read_server_body(kind: u8, r: &mut Reader<'_>) -> Result<ServerMessage, ProtoError> {
    match kind {
        KIND_SERVER_HELLO => read_hello(r).map(ServerMessage::Hello),
        KIND_AUTH_ACCEPTED => Ok(ServerMessage::AuthAccepted(AuthAccepted {
            session_id: r.read_u64()?,
            server_time_s: r.read_u64()?,
        })),
        KIND_PROTOCOL_ERROR => Ok(ServerMessage::Error(ProtocolErrorFrame {
            code: ProtocolErrorCode::from_raw(r.read_u8()?)?,
            detail_code: r.read_u16()?,
        })),
        KIND_QUEUE_STATUS => Ok(ServerMessage::QueueStatus(QueueStatus {
            league: League::from_raw(r.read_u8()?)?,
            waiting_count: r.read_u32()?,
        })),
        KIND_ROOM_CREATED => Ok(ServerMessage::RoomCreated(RoomCreated {
            code: RoomCode::parse(r.read_array::<ROOM_CODE_LEN>()?)?,
            league: League::from_raw(r.read_u8()?)?,
        })),
        KIND_MATCH_STARTED => read_match_started(r).map(ServerMessage::MatchStarted),
        KIND_TURN_RESOLVED => read_turn_resolved(r).map(ServerMessage::TurnResolved),
        KIND_MATCH_ENDED => read_match_ended(r).map(ServerMessage::MatchEnded),
        KIND_SERVER_PONG => Ok(ServerMessage::Pong { seq: r.read_u32()? }),
        _ => Err(ProtoError::UnknownFrameKind(kind)),
    }
}

fn write_hello(h: &ServerHello, w: &mut Writer<'_>) -> Result<(), ProtoError> {
    if h.pow_difficulty > MAX_POW_DIFFICULTY {
        return Err(ProtoError::InvalidPowDifficulty(h.pow_difficulty));
    }
    if h.supported_alg_mask == 0 || (h.supported_alg_mask & !ALG_MASK_ED25519) != 0 {
        return Err(ProtoError::InvalidAlgMask(h.supported_alg_mask));
    }
    w.write_slice(&h.challenge_nonce)?;
    w.write_slice(&h.rules_digest)?;
    w.write_u64(h.server_time_s)?;
    w.write_u64(h.expires_at_s)?;
    w.write_u8(h.pow_difficulty)?;
    w.write_u8(h.supported_alg_mask)
}

fn read_hello(r: &mut Reader<'_>) -> Result<ServerHello, ProtoError> {
    let challenge_nonce = r.read_array::<CHALLENGE_NONCE_LEN>()?;
    let rules_digest = r.read_array::<32>()?;
    let server_time_s = r.read_u64()?;
    let expires_at_s = r.read_u64()?;
    let pow_difficulty = r.read_u8()?;
    let supported_alg_mask = r.read_u8()?;
    if pow_difficulty > MAX_POW_DIFFICULTY {
        return Err(ProtoError::InvalidPowDifficulty(pow_difficulty));
    }
    if supported_alg_mask == 0 || (supported_alg_mask & !ALG_MASK_ED25519) != 0 {
        return Err(ProtoError::InvalidAlgMask(supported_alg_mask));
    }
    Ok(ServerHello {
        challenge_nonce,
        rules_digest,
        server_time_s,
        expires_at_s,
        pow_difficulty,
        supported_alg_mask,
    })
}

fn write_match_started(m: &MatchStarted, w: &mut Writer<'_>) -> Result<(), ProtoError> {
    if m.your_side > 2 {
        return Err(ProtoError::InvalidSide(m.your_side));
    }
    w.write_u64(m.match_id)?;
    w.write_u8(m.league.as_u8())?;
    w.write_u8(m.your_side)?;
    write_nickname(w, &m.opponent_nick)?;
    write_battle_state(w, &m.initial_state)
}

fn read_match_started(r: &mut Reader<'_>) -> Result<MatchStarted, ProtoError> {
    let match_id = r.read_u64()?;
    let league = League::from_raw(r.read_u8()?)?;
    let your_side = r.read_u8()?;
    if your_side > 2 {
        return Err(ProtoError::InvalidSide(your_side));
    }
    Ok(MatchStarted {
        match_id,
        league,
        your_side,
        opponent_nick: read_nickname(r)?,
        initial_state: read_battle_state(r)?,
    })
}

fn write_turn_resolved(t: &TurnResolved, w: &mut Writer<'_>) -> Result<(), ProtoError> {
    let actual = t.events.as_slice().len();
    if t.summary.events_written != actual {
        return Err(ProtoError::InvalidEventCount {
            count: u8::try_from(actual).unwrap_or(u8::MAX),
            max: t.summary.events_written,
        });
    }
    w.write_u64(t.match_id)?;
    write_turn_summary(w, &t.summary)?;
    write_events(w, &t.events)
}

fn read_turn_resolved(r: &mut Reader<'_>) -> Result<TurnResolved, ProtoError> {
    let match_id = r.read_u64()?;
    let summary = read_turn_summary(r)?;
    let events = read_events(r)?;
    if summary.events_written != events.as_slice().len() {
        return Err(ProtoError::InvalidEventCount {
            count: u8::try_from(events.as_slice().len()).unwrap_or(u8::MAX),
            max: summary.events_written,
        });
    }
    Ok(TurnResolved {
        match_id,
        summary,
        events,
    })
}

fn write_match_ended(e: &MatchEnded, w: &mut Writer<'_>) -> Result<(), ProtoError> {
    if e.winner_side > 2 {
        return Err(ProtoError::InvalidSide(e.winner_side));
    }
    w.write_u64(e.match_id)?;
    w.write_u8(e.winner_side)?;
    w.write_u8(e.reason.as_u8())?;
    w.write_i16(e.rating_delta_p0)?;
    w.write_i16(e.rating_delta_p1)
}

fn read_match_ended(r: &mut Reader<'_>) -> Result<MatchEnded, ProtoError> {
    let match_id = r.read_u64()?;
    let winner_side = r.read_u8()?;
    if winner_side > 2 {
        return Err(ProtoError::InvalidSide(winner_side));
    }
    Ok(MatchEnded {
        match_id,
        winner_side,
        reason: MatchEndReason::from_raw(r.read_u8()?)?,
        rating_delta_p0: r.read_i16()?,
        rating_delta_p1: r.read_i16()?,
    })
}
