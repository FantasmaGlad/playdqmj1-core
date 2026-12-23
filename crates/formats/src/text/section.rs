use alloc::vec::Vec;

use crate::error::FormatError;
use crate::text::{MessageTable, TextTokens};

pub const MAX_SECTIONS: usize = 256;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MessageSections<'a> {
    messages: MessageTable<'a>,
    ends: Vec<usize>,
}

impl<'a> MessageSections<'a> {
    pub fn parse(data: &'a [u8], counts: &[u8]) -> Result<Self, FormatError> {
        let (counts, []) = counts.as_chunks::<2>() else {
            return Err(FormatError::InvalidAlignment {
                table: "message sections",
                size: counts.len(),
                stride: 2,
            });
        };
        if counts.len() > MAX_SECTIONS {
            return Err(FormatError::TooManyRecords {
                table: "message sections",
                count: counts.len(),
                max: MAX_SECTIONS,
            });
        }
        let messages = MessageTable::parse(data)?;
        let held = messages.len();
        let mut declared = 0;
        let mut last_start = 0;
        let mut ends = Vec::with_capacity(counts.len());
        for count in counts {
            last_start = declared;
            declared += usize::from(u16::from_le_bytes(*count));
            ends.push(declared.min(held));
        }
        if !(last_start..=declared).contains(&held) {
            return Err(FormatError::InvalidRecordCount {
                table: "message sections",
                declared,
                actual: held,
            });
        }
        Ok(Self { messages, ends })
    }

    pub fn section_count(&self) -> usize {
        self.ends.len()
    }

    pub fn message_count(&self, section: usize) -> Option<usize> {
        let end = self.ends.get(section)?;
        Some(end - self.start(section)?)
    }

    pub fn raw(&self, section: usize, index: usize) -> Option<&'a [u8]> {
        let position = self.start(section)?.checked_add(index)?;
        let end = *self.ends.get(section)?;
        self.messages.raw(position).filter(|_| position < end)
    }

    pub fn tokens(&self, section: usize, index: usize) -> Option<TextTokens<'a>> {
        self.raw(section, index).map(TextTokens::new)
    }

    fn start(&self, section: usize) -> Option<usize> {
        match section.checked_sub(1) {
            None => Some(0),
            Some(previous) => self.ends.get(previous).copied(),
        }
    }
}
