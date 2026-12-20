use crate::error::{FormatError, read_u16_le};

pub const AI_ACTION_LEN: usize = 256;
pub const AI_CORRECT_LEN: usize = 2_048;
pub const AI_INTEL_LEN: usize = 2_560;
pub const AI_PATTERN_STRIDE: usize = 16;
pub const AI_TARGET_ALLY_LEN: usize = 1_280;
pub const AI_TARGET_ENEMY_LEN: usize = 768;
pub const AI_TARGET_ITEM_LEN: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AiTables<'a> {
    pub action: &'a [u8],
    pub correct: &'a [u8],
    pub intel: &'a [u8],
    pub pattern: &'a [u8],
    pub target_ally: &'a [u8],
    pub target_enemy: &'a [u8],
    pub target_item: &'a [u8],
}

impl<'a> AiTables<'a> {
    pub fn parse(
        action: &'a [u8],
        correct: &'a [u8],
        intel: &'a [u8],
        pattern: &'a [u8],
        target_ally: &'a [u8],
        target_enemy: &'a [u8],
        target_item: &'a [u8],
    ) -> Result<Self, FormatError> {
        check_len("AI_ActionTBL", action, AI_ACTION_LEN)?;
        check_len("AI_CorrectTbl", correct, AI_CORRECT_LEN)?;
        check_len("AI_IntelTBL", intel, AI_INTEL_LEN)?;
        if pattern.is_empty() || !pattern.len().is_multiple_of(AI_PATTERN_STRIDE) {
            return Err(FormatError::InvalidAlignment {
                table: "AI_PatternTbl",
                size: pattern.len(),
                stride: AI_PATTERN_STRIDE,
            });
        }
        check_len("AI_TargetSelectAllyTbl", target_ally, AI_TARGET_ALLY_LEN)?;
        check_len("AI_TargetSelectEnemyTbl", target_enemy, AI_TARGET_ENEMY_LEN)?;
        check_len("AI_TargetSelectItemTbl", target_item, AI_TARGET_ITEM_LEN)?;
        Ok(Self {
            action,
            correct,
            intel,
            pattern,
            target_ally,
            target_enemy,
            target_item,
        })
    }

    pub fn action_class(&self, index: usize) -> Option<u8> {
        self.action.get(index).copied()
    }

    pub fn correction(&self, index: usize) -> Option<u16> {
        let offset = index.checked_mul(2)?;
        read_u16_le(self.correct, offset).ok()
    }

    pub fn pattern_count(&self) -> usize {
        self.pattern.len() / AI_PATTERN_STRIDE
    }

    pub fn pattern_record(&self, index: usize) -> Option<&'a [u8]> {
        let start = index.checked_mul(AI_PATTERN_STRIDE)?;
        self.pattern.get(start..start + AI_PATTERN_STRIDE)
    }
}

fn check_len(table: &'static str, data: &[u8], expected: usize) -> Result<(), FormatError> {
    if data.len() != expected {
        return Err(FormatError::InvalidLength {
            table,
            expected,
            actual: data.len(),
        });
    }
    Ok(())
}
