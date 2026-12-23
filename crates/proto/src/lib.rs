#![no_std]

mod auth;
mod board;
mod client;
mod codec;
mod coded;
mod error;
mod events;
mod fault;
mod frame;
mod identity;
mod log_event;
mod marks;
mod matches;
mod orders;
mod seed;
mod server;
mod server_name;
mod shown;
mod sides;
mod team;

pub use auth::{
    AUTH_TRANSCRIPT_MAX_LEN, AuthChallenge, AuthClaims, AuthTranscript, ClientAuth,
    SignatureVerifier, Version, build_auth_transcript, verify_client_auth,
};
pub use board::{Board, MAX_FOES};
pub use client::{
    ClientMessage, MAX_CLIENT_PAYLOAD, QueueJoin, RoomCreate, RoomJoin, SubmitOrders,
};
pub use error::ProtoError;
pub use events::{EventIter, Events};
pub use fault::{ActionFault, ErrorDetail, ProtocolErrorCode, ProtocolErrorFrame, TeamFault};
pub use frame::{
    FRAME_HEADER_LEN, Incoming, MAX_CLIENT_FRAME, MAX_SERVER_FRAME, OPTIONAL_KIND, PROTO_MAGIC,
    PROTO_VERSION, decode_client_frame, decode_server_frame, encode_client_frame,
    encode_server_frame,
};
pub use identity::{
    ALG_MASK_ED25519, CHALLENGE_NONCE_LEN, CLIENT_NONCE_LEN, KEY_ID_LEN, KeyId, MAX_NICKNAME_LEN,
    MAX_POW_DIFFICULTY, Nickname, PUBLIC_KEY_LEN, ROOM_CODE_LEN, RoomCode, SIGNATURE_LEN,
    SignatureAlgorithm, leading_zero_bits, pow_digest, solve_pow, verify_pow,
};
pub use log_event::MAX_CHANCE_BP;
pub use matches::{
    League, MatchEndReason, MatchEnded, MatchStarted, OpponentState, OpponentStatus, PlayerCard,
    RatingChange, TurnResolved,
};
pub use orders::OrderList;
pub use seed::{
    COMMITMENT_LEN, DIGEST_KEY_LEN, DigestKey, SEED_LEN, TURN_DIGEST_LEN, seed_commitment,
    seed_turn, turn_digest, turn_prng_words, verify_seed,
};
pub use server::{
    AuthAccepted, MAX_ROOM_PLAYERS, MAX_SERVER_PAYLOAD, Notice, NoticeKind, QueueStatus,
    RULES_DIGEST_LEN, RoomCreated, RoomStatus, ServerHello, ServerMessage,
};
pub use server_name::{MAX_SERVER_NAME_LEN, ServerName};
pub use shown::ShownEvent;
pub use sides::SPECTATOR_SIDE;
pub use team::{MAX_SKILL_POINTS, MAX_STAT_VALUE, Team};

pub use playdqmj1_sim::{
    FighterStats, MAX_LEVEL, MAX_TEAM_SIZE, MAX_TENSION, MonsterOrigin, Outline, SKILL_GROUP_COUNT,
    SkillGroup, TeamMember,
};
