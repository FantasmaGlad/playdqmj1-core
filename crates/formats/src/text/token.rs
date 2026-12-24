use crate::error::FormatError;
use crate::text::glyph::GLYPH_COUNT;

pub const TEXT_END: u8 = 0xFF;
pub(crate) const INSERT: u8 = 0xD0;

const MAX_ARGUMENTS: usize = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextCommand {
    code: u8,
    arguments: [u8; MAX_ARGUMENTS],
}

impl TextCommand {
    pub const PLAY_STREAM: u8 = 0xE5;
    pub const PLAY_MUSIC: u8 = 0xE6;
    pub const PLAY_SOUND: u8 = 0xE7;
    pub const PAUSE: u8 = 0xE9;
    pub const ASK: u8 = 0xEC;
    pub const NAME: u8 = 0xF0;
    pub const DELAY: u8 = 0xFA;
    pub const AWAIT_KEY: u8 = 0xFB;
    pub const CLEAR: u8 = 0xFD;

    pub const fn code(&self) -> u8 {
        self.code
    }

    pub fn arguments(&self) -> &[u8] {
        &self.arguments[..argument_count(self.code)]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextToken {
    Glyph(u8),
    LineBreak,
    Insert(u8),
    PlayerName,
    Command(TextCommand),
}

pub(super) const fn argument_count(code: u8) -> usize {
    match code {
        INSERT | 0xE0 | 0xE5..=0xE7 | 0xF0 | 0xF9 => 1,
        0xE8 | 0xF4 | 0xFA => 2,
        _ => 0,
    }
}

#[derive(Debug, Clone)]
pub struct TextTokens<'a> {
    rest: &'a [u8],
}

impl<'a> TextTokens<'a> {
    pub const fn new(message: &'a [u8]) -> Self {
        Self { rest: message }
    }

    pub const fn rest(&self) -> &'a [u8] {
        self.rest
    }

    fn command(&mut self, code: u8) -> Result<TextToken, FormatError> {
        let count = argument_count(code);
        let Some((given, rest)) = self.rest.split_at_checked(count) else {
            let actual = self.rest.len();
            self.rest = &[];
            return Err(FormatError::TruncatedCommand {
                code,
                expected: count,
                actual,
            });
        };
        self.rest = rest;
        let mut arguments = [0; MAX_ARGUMENTS];
        arguments[..count].copy_from_slice(given);
        Ok(match code {
            INSERT => TextToken::Insert(arguments[0]),
            0xF5 => TextToken::PlayerName,
            0xFE => TextToken::LineBreak,
            _ => TextToken::Command(TextCommand { code, arguments }),
        })
    }
}

impl Iterator for TextTokens<'_> {
    type Item = Result<TextToken, FormatError>;

    fn next(&mut self) -> Option<Self::Item> {
        let (&code, rest) = self.rest.split_first()?;
        if code == TEXT_END {
            self.rest = &[];
            return None;
        }
        self.rest = rest;
        if usize::from(code) < GLYPH_COUNT {
            return Some(Ok(TextToken::Glyph(code)));
        }
        Some(self.command(code))
    }
}
