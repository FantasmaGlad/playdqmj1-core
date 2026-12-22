use core::num::NonZeroU64;

use playdqmj1_sim::BattleWinner;

use crate::board::{Board, read_board, write_board};
use crate::codec::{Reader, Writer};
use crate::coded::coded_enum;
use crate::error::ProtoError;
use crate::events::{Events, read_events, write_events};
use crate::identity::{KeyId, Nickname, read_nickname, write_nickname};
use crate::seed::{COMMITMENT_LEN, SEED_LEN, TURN_DIGEST_LEN};
use crate::sides::{winner_code, winner_from_code};

const NO_WINNER: u8 = 3;
const ORDERS_RECEIVED: u8 = 1;
const DISCONNECTED: u8 = 2;
const RETURNED: u8 = 3;

coded_enum! {
    League: u8, as_u8, InvalidLeague {
        Vanilla = 1,
        Untested = 2,
    }
}

coded_enum! {
    MatchEndReason: u8, as_u8, InvalidMatchEndReason {
        Knockout = 1,
        Forfeit = 2,
        Timeout = 3,
        Disconnect = 4,
        TurnLimit = 5,
        Cancelled = 6,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlayerCard {
    pub nickname: Nickname,
    pub key_id: KeyId,
    pub rating: i16,
    pub ranked: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MatchStarted {
    pub match_id: u64,
    pub league: League,
    pub ranked: bool,
    pub your_side: u8,
    pub resumed: bool,
    pub turn: u16,
    pub deadline_ms: u64,
    pub seed_commitment: [u8; COMMITMENT_LEN],
    pub players: [PlayerCard; 2],
    pub board: Board,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TurnResolved<'a> {
    pub match_id: u64,
    pub turn: u16,
    pub turn_digest: [u8; TURN_DIGEST_LEN],
    pub next_deadline_ms: Option<NonZeroU64>,
    pub board: Board,
    pub events: Events<'a>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RatingChange {
    pub before: i16,
    pub after: i16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MatchEnded {
    pub match_id: u64,
    pub winner: Option<BattleWinner>,
    pub reason: MatchEndReason,
    pub turns: u16,
    pub seed: [u8; SEED_LEN],
    pub ratings: Option<[RatingChange; 2]>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpponentState {
    OrdersReceived,
    Disconnected { resume_deadline_ms: u64 },
    Returned,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OpponentStatus {
    pub match_id: u64,
    pub state: OpponentState,
}

impl MatchStarted {
    fn check_side(&self) -> Result<(), ProtoError> {
        if self.board.viewer() == self.your_side {
            Ok(())
        } else {
            Err(ProtoError::InvalidSide(self.your_side))
        }
    }
}

impl TurnResolved<'_> {
    fn check_viewer(&self) -> Result<(), ProtoError> {
        self.events.check_viewer(self.board.viewer())
    }
}

impl MatchEnded {
    fn check_outcome(&self) -> Result<(), ProtoError> {
        let cancelled = self.reason == MatchEndReason::Cancelled;
        if cancelled == self.winner.is_none() && !(cancelled && self.ratings.is_some()) {
            Ok(())
        } else {
            Err(ProtoError::InvalidOutcome)
        }
    }
}

pub(crate) fn write_match_started(
    w: &mut Writer<'_>,
    started: &MatchStarted,
) -> Result<(), ProtoError> {
    started.check_side()?;
    w.write_u64(started.match_id)?;
    w.write_u8(started.league.as_u8())?;
    w.write_bool(started.ranked)?;
    w.write_u8(started.your_side)?;
    w.write_bool(started.resumed)?;
    w.write_u16(started.turn)?;
    w.write_u64(started.deadline_ms)?;
    w.write_slice(&started.seed_commitment)?;
    for card in &started.players {
        write_card(w, card)?;
    }
    write_board(w, &started.board)
}

pub(crate) fn read_match_started(r: &mut Reader<'_>) -> Result<MatchStarted, ProtoError> {
    let started = MatchStarted {
        match_id: r.read_u64()?,
        league: League::from_raw(r.read_u8()?)?,
        ranked: r.read_bool()?,
        your_side: r.read_u8()?,
        resumed: r.read_bool()?,
        turn: r.read_u16()?,
        deadline_ms: r.read_u64()?,
        seed_commitment: r.read_array()?,
        players: [read_card(r)?, read_card(r)?],
        board: read_board(r)?,
    };
    started.check_side()?;
    Ok(started)
}

fn write_card(w: &mut Writer<'_>, card: &PlayerCard) -> Result<(), ProtoError> {
    write_nickname(w, &card.nickname)?;
    w.write_slice(card.key_id.as_bytes())?;
    w.write_i16(card.rating)?;
    w.write_bool(card.ranked)
}

fn read_card(r: &mut Reader<'_>) -> Result<PlayerCard, ProtoError> {
    Ok(PlayerCard {
        nickname: read_nickname(r)?,
        key_id: KeyId(r.read_array()?),
        rating: r.read_i16()?,
        ranked: r.read_bool()?,
    })
}

pub(crate) fn write_turn_resolved(
    w: &mut Writer<'_>,
    resolved: &TurnResolved<'_>,
) -> Result<(), ProtoError> {
    resolved.check_viewer()?;
    w.write_u64(resolved.match_id)?;
    w.write_u16(resolved.turn)?;
    w.write_slice(&resolved.turn_digest)?;
    w.write_u64(resolved.next_deadline_ms.map_or(0, NonZeroU64::get))?;
    write_board(w, &resolved.board)?;
    write_events(w, &resolved.events)
}

pub(crate) fn read_turn_resolved<'a>(r: &mut Reader<'a>) -> Result<TurnResolved<'a>, ProtoError> {
    let resolved = TurnResolved {
        match_id: r.read_u64()?,
        turn: r.read_u16()?,
        turn_digest: r.read_array()?,
        next_deadline_ms: NonZeroU64::new(r.read_u64()?),
        board: read_board(r)?,
        events: read_events(r)?,
    };
    resolved.check_viewer()?;
    Ok(resolved)
}

pub(crate) fn write_match_ended(w: &mut Writer<'_>, ended: &MatchEnded) -> Result<(), ProtoError> {
    ended.check_outcome()?;
    w.write_u64(ended.match_id)?;
    w.write_u8(ended.winner.map_or(Ok(NO_WINNER), winner_code)?)?;
    w.write_u8(ended.reason.as_u8())?;
    w.write_u16(ended.turns)?;
    w.write_slice(&ended.seed)?;
    w.write_bool(ended.ratings.is_some())?;
    for change in ended.ratings.iter().flatten() {
        w.write_i16(change.before)?;
        w.write_i16(change.after)?;
    }
    Ok(())
}

pub(crate) fn read_match_ended(r: &mut Reader<'_>) -> Result<MatchEnded, ProtoError> {
    let ended = MatchEnded {
        match_id: r.read_u64()?,
        winner: match r.read_u8()? {
            NO_WINNER => None,
            code => Some(winner_from_code(code)?),
        },
        reason: MatchEndReason::from_raw(r.read_u8()?)?,
        turns: r.read_u16()?,
        seed: r.read_array()?,
        ratings: if r.read_bool()? {
            Some([read_rating(r)?, read_rating(r)?])
        } else {
            None
        },
    };
    ended.check_outcome()?;
    Ok(ended)
}

fn read_rating(r: &mut Reader<'_>) -> Result<RatingChange, ProtoError> {
    Ok(RatingChange {
        before: r.read_i16()?,
        after: r.read_i16()?,
    })
}

pub(crate) fn write_opponent_status(
    w: &mut Writer<'_>,
    status: &OpponentStatus,
) -> Result<(), ProtoError> {
    w.write_u64(status.match_id)?;
    match status.state {
        OpponentState::OrdersReceived => w.write_u8(ORDERS_RECEIVED),
        OpponentState::Disconnected { resume_deadline_ms } => {
            w.write_u8(DISCONNECTED)?;
            w.write_u64(resume_deadline_ms)
        }
        OpponentState::Returned => w.write_u8(RETURNED),
    }
}

pub(crate) fn read_opponent_status(
    r: &mut Reader<'_>,
) -> Result<Option<OpponentStatus>, ProtoError> {
    let match_id = r.read_u64()?;
    let state = match r.read_u8()? {
        ORDERS_RECEIVED => OpponentState::OrdersReceived,
        DISCONNECTED => OpponentState::Disconnected {
            resume_deadline_ms: r.read_u64()?,
        },
        RETURNED => OpponentState::Returned,
        _ => return Ok(None),
    };
    Ok(Some(OpponentStatus { match_id, state }))
}
