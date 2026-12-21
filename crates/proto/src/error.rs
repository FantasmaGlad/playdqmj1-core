use core::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProtoError {
    InvalidMagic { expected: [u8; 4], actual: [u8; 4] },
    UnsupportedVersion { expected: u8, actual: u8 },
    UnknownFrameKind(u8),
    PayloadTooLarge { size: usize, max: usize },
    LengthMismatch { declared: usize, actual: usize },
    BufferTooSmall { required: usize, available: usize },
    Truncated { expected: usize, actual: usize },
    TrailingBytes { remaining: usize },
    InvalidBool(u8),
    InvalidBattleMode(u8),
    InvalidSlot(u8),
    InvalidLeague(u8),
    InvalidAlgorithm(u8),
    InvalidRoomCode,
    InvalidRoomRole(u8),
    InvalidNickname,
    InvalidTeamSize { count: u8, max: usize },
    InvalidCombatant { index: u8 },
    InvalidActionCount { count: u8, max: usize },
    InvalidActionKind(u8),
    InvalidEventCount { count: u8, max: usize },
    InvalidOutcomeTag(u8),
    InvalidStatKind(u8),
    InvalidErrorCode(u8),
    InvalidMatchEndReason(u8),
    InvalidSide(u8),
    InvalidPowDifficulty(u8),
    InvalidAlgMask(u8),
    KeyIdMismatch,
    InsufficientProofOfWork { required: u8, actual: u8 },
    SignatureRejected,
}

impl fmt::Display for ProtoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::InvalidMagic { expected, actual } => {
                write!(
                    f,
                    "invalid frame magic: expected {expected:?}, got {actual:?}"
                )
            }
            Self::UnsupportedVersion { expected, actual } => {
                write!(
                    f,
                    "unsupported protocol version {actual}, expected {expected}"
                )
            }
            Self::UnknownFrameKind(kind) => write!(f, "unknown frame kind {kind:#04x}"),
            Self::PayloadTooLarge { size, max } => {
                write!(f, "payload size {size} exceeds maximum {max}")
            }
            Self::LengthMismatch { declared, actual } => {
                write!(
                    f,
                    "declared payload length {declared} differs from {actual}"
                )
            }
            Self::BufferTooSmall {
                required,
                available,
            } => write!(
                f,
                "output buffer too small: need {required}, have {available}"
            ),
            Self::Truncated { expected, actual } => {
                write!(f, "truncated frame: need {expected} bytes, got {actual}")
            }
            Self::TrailingBytes { remaining } => {
                write!(f, "unexpected {remaining} trailing bytes in frame")
            }
            Self::InvalidBool(raw) => write!(f, "invalid boolean byte {raw}"),
            Self::InvalidBattleMode(raw) => write!(f, "invalid battle mode {raw:#04x}"),
            Self::InvalidSlot(slot) => write!(f, "invalid battle slot {slot}"),
            Self::InvalidLeague(raw) => write!(f, "invalid league discriminant {raw}"),
            Self::InvalidAlgorithm(raw) => write!(f, "invalid signature algorithm {raw}"),
            Self::InvalidRoomCode => write!(f, "invalid room code"),
            Self::InvalidRoomRole(raw) => write!(f, "invalid room role {raw}"),
            Self::InvalidNickname => write!(f, "invalid nickname"),
            Self::InvalidTeamSize { count, max } => {
                write!(f, "invalid team size {count} (max {max})")
            }
            Self::InvalidCombatant { index } => write!(f, "invalid combatant at index {index}"),
            Self::InvalidActionCount { count, max } => {
                write!(f, "invalid action count {count} (max {max})")
            }
            Self::InvalidActionKind(raw) => write!(f, "invalid action kind {raw}"),
            Self::InvalidEventCount { count, max } => {
                write!(f, "invalid event count {count} (max {max})")
            }
            Self::InvalidOutcomeTag(raw) => write!(f, "invalid outcome tag {raw}"),
            Self::InvalidStatKind(raw) => write!(f, "invalid stat kind {raw}"),
            Self::InvalidErrorCode(raw) => write!(f, "invalid error code {raw}"),
            Self::InvalidMatchEndReason(raw) => write!(f, "invalid match end reason {raw}"),
            Self::InvalidSide(raw) => write!(f, "invalid battle side {raw}"),
            Self::InvalidPowDifficulty(diff) => {
                write!(f, "proof of work difficulty {diff} exceeds limit")
            }
            Self::InvalidAlgMask(mask) => write!(f, "invalid algorithm mask {mask:#04x}"),
            Self::KeyIdMismatch => write!(f, "key_id does not match public key digest"),
            Self::InsufficientProofOfWork { required, actual } => {
                write!(
                    f,
                    "proof of work has {actual} leading zero bits, need {required}"
                )
            }
            Self::SignatureRejected => write!(f, "signature verification failed"),
        }
    }
}

impl core::error::Error for ProtoError {}
