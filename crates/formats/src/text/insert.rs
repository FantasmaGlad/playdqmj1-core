use crate::text::token::argument_count;

const INSERT: u8 = 0xD0;
const MAX_BRANCHES: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextInsert {
    CapitalNext,
    Amount(u8),
    Count(u8),
    Name(NameForm),
    ReadyName(ReadyName),
    Tactic,
    SkillGroup,
    WordEnding(u8),
    Choice(Choice),
    Mark(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Named {
    Item,
    Species,
    Actor,
    Target,
    Action,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Article {
    Absent,
    Definite,
    Indefinite,
    AfterDefinite,
    AfterIndefinite,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NameForm {
    pub named: Named,
    pub article: Article,
    pub plural: bool,
    pub case: Option<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadyName {
    Actor,
    Target,
    Item,
    Species,
    Player,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BareName {
    Actor,
    Target,
    Next,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Condition {
    AmountIsOne(u8),
    AmountIsOneManyOrNone,
    EndsWithS(ReadyName),
    StartsWithVowel(BareName),
    GenderOf(Named),
    ItemIsPlural,
    ActorIsOwnMonster,
    TargetsDiffer,
    TargetIsAlly,
    TargetIsAlone,
    TargetHasName,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Choice {
    pub condition: Condition,
    marks: &'static [u8],
}

const CHOICES: [(u8, Condition, &[u8]); 24] = [
    (0x09, Condition::AmountIsOne(0), &[0x0C, 0x0D]),
    (0x0B, Condition::AmountIsOne(1), &[0x0C, 0x0D]),
    (0x19, Condition::ItemIsPlural, &[0x1A, 0x1B]),
    (0x1C, Condition::EndsWithS(ReadyName::Item), &[0x1D, 0x1E]),
    (
        0x29,
        Condition::EndsWithS(ReadyName::Species),
        &[0x2A, 0x2B],
    ),
    (0x2C, Condition::EndsWithS(ReadyName::Target), &[0x2D, 0x2E]),
    (0x33, Condition::GenderOf(Named::Actor), &[0x34, 0x35, 0x36]),
    (0x37, Condition::EndsWithS(ReadyName::Actor), &[0x38, 0x39]),
    (
        0x3A,
        Condition::StartsWithVowel(BareName::Actor),
        &[0x3B, 0x3C],
    ),
    (0x3D, Condition::ActorIsOwnMonster, &[0x3E, 0x3F]),
    (0x43, Condition::TargetsDiffer, &[0x44, 0x45]),
    (
        0x46,
        Condition::GenderOf(Named::Target),
        &[0x47, 0x48, 0x49],
    ),
    (
        0x4A,
        Condition::StartsWithVowel(BareName::Target),
        &[0x4B, 0x4C],
    ),
    (
        0x53,
        Condition::GenderOf(Named::Action),
        &[0x54, 0x55, 0x56],
    ),
    (
        0x57,
        Condition::StartsWithVowel(BareName::Next),
        &[0x58, 0x59],
    ),
    (0x5A, Condition::TargetIsAlly, &[0x5B, 0x5C]),
    (0x5D, Condition::TargetIsAlone, &[0x5E, 0x5F]),
    (
        0x65,
        Condition::GenderOf(Named::Species),
        &[0x66, 0x67, 0x68],
    ),
    (0x69, Condition::GenderOf(Named::Item), &[0x6A, 0x6B, 0x6C]),
    (0x78, Condition::TargetHasName, &[0x79, 0x7A]),
    (0x7B, Condition::TargetHasName, &[0x7C, 0x7D]),
    (0xC0, Condition::EndsWithS(ReadyName::Player), &[0xC1, 0xC2]),
    (0xC3, Condition::EndsWithS(ReadyName::Other), &[0xC4, 0xC5]),
    (0xC7, Condition::AmountIsOneManyOrNone, &[0xC8, 0xC9, 0xCA]),
];

impl TextInsert {
    pub fn from_code(code: u8) -> Option<Self> {
        Some(match code {
            0x01 => Self::CapitalNext,
            0x08 => Self::Amount(0),
            0x0A => Self::Amount(1),
            0x10..=0x15 => Self::Name(plain(Named::Item, code)),
            0x20..=0x25 => Self::Name(plain(Named::Species, code)),
            0x30..=0x32 => Self::Name(person(Named::Actor, code)),
            0x40..=0x42 => Self::Name(person(Named::Target, code)),
            0x50 => Self::Name(form(Named::Action, Article::Absent, false)),
            0x51 => Self::Name(form(Named::Action, Article::Definite, false)),
            0x52 => Self::Name(form(Named::Action, Article::Indefinite, false)),
            0x60 => Self::Tactic,
            0x61 => Self::SkillGroup,
            0x62 => Self::ReadyName(ReadyName::Target),
            0x63 => Self::ReadyName(ReadyName::Actor),
            0x64 => Self::ReadyName(ReadyName::Other),
            0x70..=0x77 => Self::Count(code & 7),
            0x80..=0x8F => Self::Name(declined(Named::Item, code)),
            0x90..=0x9F => Self::Name(declined(Named::Species, code)),
            0xA0..=0xAF => Self::Name(declined_person(Named::Actor, code)),
            0xB0..=0xBF => Self::Name(declined_person(Named::Target, code)),
            0xC6 => Self::Name(NameForm {
                case: Some(0),
                ..form(Named::Species, Article::AfterIndefinite, false)
            }),
            0xEB..=0xFE => Self::WordEnding(code),
            _ => return find_choice(code).map(Self::Choice).or(find_mark(code)),
        })
    }
}

fn find_choice(code: u8) -> Option<Choice> {
    let found = CHOICES.iter().find(|(known, ..)| *known == code)?;
    Some(Choice {
        condition: found.1,
        marks: found.2,
    })
}

fn find_mark(code: u8) -> Option<TextInsert> {
    let known = CHOICES.iter().any(|(.., marks)| marks.contains(&code));
    known.then_some(TextInsert::Mark(code))
}

const fn form(named: Named, article: Article, plural: bool) -> NameForm {
    NameForm {
        named,
        article,
        plural,
        case: None,
    }
}

const fn plain(named: Named, code: u8) -> NameForm {
    match code & 0x0F {
        0 => form(named, Article::Absent, false),
        1 => form(named, Article::Absent, true),
        2 => form(named, Article::Indefinite, false),
        3 => form(named, Article::Definite, false),
        4 => form(named, Article::Indefinite, true),
        _ => form(named, Article::Definite, true),
    }
}

const fn person(named: Named, code: u8) -> NameForm {
    match code & 0x0F {
        0 => form(named, Article::Absent, false),
        1 => form(named, Article::Indefinite, false),
        _ => form(named, Article::Definite, false),
    }
}

const fn declined(named: Named, code: u8) -> NameForm {
    let article = if code & 4 == 0 {
        Article::Indefinite
    } else {
        Article::Definite
    };
    NameForm {
        named,
        article,
        plural: code & 8 != 0,
        case: Some(code & 3),
    }
}

const fn declined_person(named: Named, code: u8) -> NameForm {
    let article = match code & 0x0C {
        0 => Article::AfterDefinite,
        4 => Article::AfterIndefinite,
        8 => Article::Definite,
        _ => Article::Indefinite,
    };
    NameForm {
        named,
        article,
        plural: false,
        case: Some(code & 3),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Branches<'a> {
    texts: [&'a [u8]; MAX_BRANCHES],
    len: usize,
    pub rest: &'a [u8],
    pub missing_mark: Option<u8>,
}

impl<'a> Branches<'a> {
    pub fn texts(&self) -> &[&'a [u8]] {
        &self.texts[..self.len]
    }
}

impl Choice {
    pub fn split<'a>(&self, after: &'a [u8]) -> Branches<'a> {
        let mut branches = Branches {
            texts: [&[]; MAX_BRANCHES],
            len: 0,
            rest: after,
            missing_mark: None,
        };
        for (text, &mark) in branches.texts.iter_mut().zip(self.marks) {
            let Some(end) = mark_position(branches.rest, mark) else {
                branches.missing_mark = Some(mark);
                break;
            };
            *text = &branches.rest[..end];
            branches.rest = &branches.rest[end + 2..];
            branches.len += 1;
        }
        branches
    }
}

fn mark_position(text: &[u8], mark: u8) -> Option<usize> {
    let mut at = 0;
    while let Some(&code) = text.get(at) {
        if code == INSERT && text.get(at + 1) == Some(&mark) {
            return Some(at);
        }
        at += 1 + argument_count(code);
    }
    None
}
