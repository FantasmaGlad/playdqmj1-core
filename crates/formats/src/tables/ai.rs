use crate::error::{FormatError, read_u16_le};

pub const AI_ACTION_LEN: usize = 256;
pub const AI_CORRECT_LEN: usize = 2_048;
pub const AI_INTEL_LEN: usize = 2_560;
pub const AI_PATTERN_STRIDE: usize = 16;
pub const AI_PATTERN_RULES: usize = 40;
pub const AI_RULE_SIZE: usize = 6;
pub const AI_PATTERN_BLOCK_BYTES: usize = AI_PATTERN_RULES * AI_RULE_SIZE;
pub const AI_INTEL_LEVELS: usize = 5;
pub const AI_TACTIC_COUNT: usize = 4;
pub const AI_RULE_TERMINATOR: u16 = 0xFFFF;
pub const AI_SCORE_VETO: i16 = i16::MIN;
pub const AI_TARGET_ALLY_LEN: usize = 1_280;
pub const AI_TARGET_ENEMY_LEN: usize = 768;
pub const AI_TARGET_ITEM_LEN: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AiPatternRule {
    pub condition_id: u16,
    pub score_if_true: i16,
    pub score_if_false: i16,
}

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

    pub fn tactic_correction(&self, tokugi_id: u8, tactic: u8) -> Option<i16> {
        let slot = usize::from(tokugi_id)
            .checked_mul(AI_TACTIC_COUNT)?
            .checked_add(usize::from(tactic.min(3)))?;
        let offset = slot.checked_mul(2)?;
        let raw = read_u16_le(self.correct, offset).ok()?;
        Some(i16::from_le_bytes(raw.to_le_bytes()))
    }

    pub fn intel_allows(&self, condition_id: u16, intel_level: u8) -> bool {
        let level = usize::from(intel_level.min(4));
        let Some(idx) = usize::from(condition_id)
            .checked_mul(AI_INTEL_LEVELS)
            .and_then(|base| base.checked_add(level))
        else {
            return false;
        };
        self.intel.get(idx).copied().unwrap_or(0) != 0
    }

    pub fn pattern_count(&self) -> usize {
        self.pattern.len() / AI_PATTERN_STRIDE
    }

    pub fn pattern_group_count(&self) -> usize {
        self.pattern.len() / AI_PATTERN_BLOCK_BYTES
    }

    pub fn pattern_record(&self, index: usize) -> Option<&'a [u8]> {
        let start = index.checked_mul(AI_PATTERN_STRIDE)?;
        let end = start.checked_add(AI_PATTERN_STRIDE)?;
        self.pattern.get(start..end)
    }

    pub fn pattern_rule(&self, class_id: u8, rule_index: usize) -> Option<AiPatternRule> {
        if rule_index >= AI_PATTERN_RULES {
            return None;
        }
        let base = usize::from(class_id)
            .checked_mul(AI_PATTERN_BLOCK_BYTES)?
            .checked_add(rule_index.checked_mul(AI_RULE_SIZE)?)?;
        let off_true = base.checked_add(2)?;
        let off_false = base.checked_add(4)?;
        Some(AiPatternRule {
            condition_id: read_u16_le(self.pattern, base).ok()?,
            score_if_true: i16::from_le_bytes(
                read_u16_le(self.pattern, off_true).ok()?.to_le_bytes(),
            ),
            score_if_false: i16::from_le_bytes(
                read_u16_le(self.pattern, off_false).ok()?.to_le_bytes(),
            ),
        })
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
