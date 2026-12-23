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
    CountTooLarge(usize),
    InvalidBool(u8),
    InvalidSlot(u8),
    InvalidSide(u8),
    InvalidLeague(u8),
    InvalidAlgorithm(u8),
    InvalidRoomCode,
    InvalidRoomRole(u8),
    InvalidNickname,
    InvalidServerName,
    InvalidTeamSize { count: usize, max: usize },
    InvalidOrigin { index: u8 },
    InvalidStats { index: u8 },
    InvalidTraits(u32),
    InvalidInventory,
    InvalidOrderCount { count: usize, max: usize },
    InvalidActionKind(u8),
    InvalidBoard,
    InvalidView { slot: u8 },
    InvalidModifiers,
    InvalidSideFlags(u8),
    InvalidEventCount { count: usize, max: usize },
    InvalidEventTag(u8),
    InvalidEventCode(u8),
    HiddenEvent { slot: u8 },
    InvalidEffectLevel(u8),
    InvalidStageLevel(i8),
    InvalidTension(u8),
    InvalidChance(u16),
    InvalidErrorCode(u8),
    InvalidErrorDetail(u16),
    InvalidMatchEndReason(u8),
    InvalidOutcome,
    InvalidRoomStatus(u8),
    InvalidNotice(u8),
    InvalidPowDifficulty(u8),
    InvalidAlgMask(u8),
    ChallengeExpired { expires_at_ms: u64, now_ms: u64 },
    KeyIdMismatch,
    InsufficientProofOfWork { required: u8, actual: u8 },
    SignatureRejected,
    SeedMismatch,
}

impl fmt::Display for ProtoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::InvalidMagic { expected, actual } => write!(
                f,
                "invalid frame magic: expected {expected:?}, got {actual:?}"
            ),
            Self::UnsupportedVersion { expected, actual } => write!(
                f,
                "unsupported protocol version {actual}, expected {expected}"
            ),
            Self::UnknownFrameKind(raw) => write!(f, "unknown frame kind {raw:#04x}"),
            Self::PayloadTooLarge { size, max } => {
                write!(f, "payload size {size} exceeds maximum {max}")
            }
            Self::LengthMismatch { declared, actual } => write!(
                f,
                "declared payload length {declared} differs from {actual}"
            ),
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
            Self::CountTooLarge(raw) => write!(f, "count {raw} does not fit its field"),
            Self::InvalidBool(raw) => write!(f, "invalid boolean byte {raw}"),
            Self::InvalidSlot(raw) => write!(f, "invalid battle slot {raw}"),
            Self::InvalidSide(raw) => write!(f, "invalid battle side {raw}"),
            Self::InvalidLeague(raw) => write!(f, "invalid league discriminant {raw}"),
            Self::InvalidAlgorithm(raw) => write!(f, "invalid signature algorithm {raw}"),
            Self::InvalidRoomCode => f.write_str("invalid room code"),
            Self::InvalidRoomRole(raw) => write!(f, "invalid room role {raw}"),
            Self::InvalidNickname => f.write_str("invalid nickname"),
            Self::InvalidServerName => f.write_str("invalid server name"),
            Self::InvalidTeamSize { count, max } => {
                write!(f, "invalid team size {count} (max {max})")
            }
            Self::InvalidOrigin { index } => {
                write!(f, "origin of team member {index} out of range")
            }
            Self::InvalidStats { index } => {
                write!(f, "stats of team member {index} out of range")
            }
            Self::InvalidTraits(raw) => write!(f, "unknown trait bits in {raw:#010x}"),
            Self::InvalidInventory => f.write_str("item stacks too many, unsorted or empty"),
            Self::InvalidOrderCount { count, max } => {
                write!(f, "invalid order count {count} (max {max})")
            }
            Self::InvalidActionKind(raw) => write!(f, "invalid action kind {raw}"),
            Self::InvalidBoard => {
                f.write_str("board slots repeated, unsorted or on the wrong side")
            }
            Self::InvalidView { slot } => write!(f, "view of slot {slot} out of range"),
            Self::InvalidModifiers => f.write_str("effect or stat stage out of range"),
            Self::InvalidSideFlags(raw) => write!(f, "invalid side flags {raw:#04x}"),
            Self::InvalidEventCount { count, max } => {
                write!(f, "invalid event count {count} (max {max})")
            }
            Self::InvalidEventTag(raw) => write!(f, "invalid event tag {raw}"),
            Self::InvalidEventCode(raw) => write!(f, "invalid event code {raw:#04x}"),
            Self::HiddenEvent { slot } => {
                write!(f, "event of slot {slot} in the form of another viewer")
            }
            Self::InvalidEffectLevel(raw) => write!(f, "invalid effect level {raw}"),
            Self::InvalidStageLevel(raw) => write!(f, "invalid stat stage {raw}"),
            Self::InvalidTension(raw) => write!(f, "invalid tension stage {raw}"),
            Self::InvalidChance(raw) => write!(f, "invalid chance of {raw} basis points"),
            Self::InvalidErrorCode(raw) => write!(f, "invalid error code {raw}"),
            Self::InvalidErrorDetail(raw) => write!(f, "invalid error detail {raw}"),
            Self::InvalidMatchEndReason(raw) => write!(f, "invalid match end reason {raw}"),
            Self::InvalidOutcome => f.write_str("winner or ratings contradict the end reason"),
            Self::InvalidRoomStatus(raw) => write!(f, "invalid room player count {raw}"),
            Self::InvalidNotice(raw) => write!(f, "invalid notice kind {raw}"),
            Self::InvalidPowDifficulty(raw) => {
                write!(f, "proof of work difficulty {raw} exceeds limit")
            }
            Self::InvalidAlgMask(raw) => write!(f, "invalid algorithm mask {raw:#04x}"),
            Self::ChallengeExpired {
                expires_at_ms,
                now_ms,
            } => write!(f, "challenge expired at {expires_at_ms}, it is {now_ms}"),
            Self::KeyIdMismatch => f.write_str("key_id does not match public key digest"),
            Self::InsufficientProofOfWork { required, actual } => write!(
                f,
                "proof of work has {actual} leading zero bits, need {required}"
            ),
            Self::SignatureRejected => f.write_str("signature verification failed"),
            Self::SeedMismatch => f.write_str("revealed seed does not match its commitment"),
        }
    }
}

impl core::error::Error for ProtoError {}
