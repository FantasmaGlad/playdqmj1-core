#![no_std]

pub mod codec;
pub mod codec_events;
pub mod codec_sim;
pub mod error;
pub mod frame;
mod frame_client;
mod frame_server;
pub mod identity;
pub mod sha256;
pub mod types;

pub use error::ProtoError;
pub use frame::{
    ClientMessage, FRAME_HEADER_LEN, MAX_FRAME_LEN, MAX_FRAME_PAYLOAD, PROTO_MAGIC, PROTO_VERSION,
    ServerMessage, decode_client_frame, decode_server_frame, encode_client_frame,
    encode_server_frame,
};
pub use identity::{
    ALG_MASK_ED25519, AUTH_TRANSCRIPT_MAX_LEN, AuthTranscript, CHALLENGE_NONCE_LEN,
    CLIENT_NONCE_LEN, KEY_ID_LEN, KeyId, MAX_NICKNAME_LEN, MAX_POW_DIFFICULTY, Nickname,
    PUBLIC_KEY_LEN, ROOM_CODE_LEN, RoomCode, SIGNATURE_LEN, SignatureAlgorithm, SignatureVerifier,
    build_auth_transcript, pow_digest, solve_pow, verify_client_auth, verify_pow,
};
pub use sha256::{Sha256, leading_zero_bits, sha256};
pub use types::{
    AuthAccepted, BattleTeamSnapshot, ClientAction, ClientAuth, League, MAX_TEAM_SIZE,
    MatchEndReason, MatchEnded, MatchStarted, ProtocolErrorCode, ProtocolErrorFrame, QueueJoin,
    QueueStatus, RoomCreate, RoomCreated, RoomJoin, RoomRole, ServerHello, SubmitTurnOrders,
    TeamMonster, TurnResolved,
};
