mod rom;

use playdqmj1_formats::text::insert::{Article, Condition, NameForm, Named, ReadyName};
use playdqmj1_formats::{FormatError, MessageTable, TextInsert, TextToken, TextTokens};
use playdqmj1_nds::Rom;

const CODES_OF_THE_GAME: u64 = 0x6157_1049_caab_bb35;
const CHOICES: [(u8, &[u8]); 24] = [
    (0x09, &[0x0C, 0x0D]),
    (0x0B, &[0x0C, 0x0D]),
    (0x19, &[0x1A, 0x1B]),
    (0x1C, &[0x1D, 0x1E]),
    (0x29, &[0x2A, 0x2B]),
    (0x2C, &[0x2D, 0x2E]),
    (0x33, &[0x34, 0x35, 0x36]),
    (0x37, &[0x38, 0x39]),
    (0x3A, &[0x3B, 0x3C]),
    (0x3D, &[0x3E, 0x3F]),
    (0x43, &[0x44, 0x45]),
    (0x46, &[0x47, 0x48, 0x49]),
    (0x4A, &[0x4B, 0x4C]),
    (0x53, &[0x54, 0x55, 0x56]),
    (0x57, &[0x58, 0x59]),
    (0x5A, &[0x5B, 0x5C]),
    (0x5D, &[0x5E, 0x5F]),
    (0x65, &[0x66, 0x67, 0x68]),
    (0x69, &[0x6A, 0x6B, 0x6C]),
    (0x78, &[0x79, 0x7A]),
    (0x7B, &[0x7C, 0x7D]),
    (0xC0, &[0xC1, 0xC2]),
    (0xC3, &[0xC4, 0xC5]),
    (0xC7, &[0xC8, 0xC9, 0xCA]),
];

fn marks_of(code: u8) -> [u8; 3] {
    let mut marks = [0; 3];
    if let Some((_, known)) = CHOICES.iter().find(|(choice, _)| *choice == code) {
        marks[..known.len()].copy_from_slice(known);
    }
    marks
}

fn encode_name(form: NameForm) -> [u8; 4] {
    let named = match form.named {
        Named::Item => 1,
        Named::Species => 2,
        Named::Actor => 3,
        Named::Target => 4,
        Named::Action => 5,
    };
    let article = match form.article {
        Article::Absent => 0,
        Article::Definite => 1,
        Article::Indefinite => 2,
        Article::AfterDefinite => 3,
        Article::AfterIndefinite => 4,
    };
    let case = form.case.unwrap_or(u8::MAX);
    [named, article, u8::from(form.plural), case]
}

fn encode(code: u8) -> [u8; 4] {
    match TextInsert::from_code(code) {
        None => [0; 4],
        Some(TextInsert::Name(form)) => encode_name(form),
        Some(TextInsert::CapitalNext) => [6, 0, 0, 0],
        Some(TextInsert::Amount(rank)) => [7, 0x20 + rank * 0x20, 0, 0],
        Some(TextInsert::Count(rank)) => [7, 0x80 + rank * 8, 0, 0],
        Some(TextInsert::ReadyName(name)) => match name {
            ReadyName::Target => [8, 0x10, 0, 0],
            ReadyName::Actor => [8, 0x20, 0, 0],
            _ => [8, 0x80, 0, 0],
        },
        Some(TextInsert::WordEnding(_)) => [9, 0, 0, 0],
        Some(TextInsert::Tactic) => [10, 0, 0, 0],
        Some(TextInsert::SkillGroup) => [10, 1, 0, 0],
        Some(TextInsert::Choice(_)) => {
            let [first, second, third] = marks_of(code);
            [11, first, second, third]
        }
        Some(TextInsert::Mark(_)) => [12, 0, 0, 0],
    }
}

#[test]
fn every_code_means_what_the_game_makes_of_it() {
    let mut digest = 0xcbf2_9ce4_8422_2325u64;
    for code in 0..=u8::MAX {
        for byte in [code].into_iter().chain(encode(code)) {
            digest = (digest ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
        }
    }
    assert_eq!(digest, CODES_OF_THE_GAME);
}

fn condition(code: u8) -> Option<Condition> {
    match TextInsert::from_code(code) {
        Some(TextInsert::Choice(choice)) => Some(choice.condition),
        _ => None,
    }
}

#[test]
fn a_choice_tells_its_condition() {
    let conditions = [
        (0x09, Condition::AmountIsOne(0)),
        (0x0B, Condition::AmountIsOne(1)),
        (0x19, Condition::ItemIsPlural),
        (0x1C, Condition::EndsWithS(ReadyName::Item)),
        (0x29, Condition::EndsWithS(ReadyName::Species)),
        (0x2C, Condition::EndsWithS(ReadyName::Target)),
        (0x33, Condition::GenderOf(Named::Actor)),
        (0x37, Condition::EndsWithS(ReadyName::Actor)),
        (0x3A, Condition::StartsWithVowel(ReadyName::Actor)),
        (0x3D, Condition::ActorIsOwnMonster),
        (0x43, Condition::TargetsDiffer),
        (0x46, Condition::GenderOf(Named::Target)),
        (0x4A, Condition::StartsWithVowel(ReadyName::Target)),
        (0x53, Condition::GenderOf(Named::Action)),
        (0x57, Condition::StartsWithVowel(ReadyName::Next)),
        (0x5A, Condition::TargetIsAlly),
        (0x5D, Condition::TargetIsAlone),
        (0x65, Condition::GenderOf(Named::Species)),
        (0x69, Condition::GenderOf(Named::Item)),
        (0x78, Condition::TargetHasName),
        (0x7B, Condition::TargetHasName),
        (0xC0, Condition::EndsWithS(ReadyName::Player)),
        (0xC3, Condition::EndsWithS(ReadyName::Other)),
        (0xC7, Condition::AmountIsOneManyOrNone),
    ];
    let known = (0..=u8::MAX).filter_map(|code| Some((code, condition(code)?)));
    assert_eq!(known.collect::<Vec<_>>(), conditions);
}

#[test]
fn a_choice_splits_the_text_at_its_marks() -> Result<(), FormatError> {
    for (code, marks) in CHOICES {
        let mut text = vec![0xD0, code];
        for (rank, &mark) in (0x10u8..).zip(marks) {
            text.extend([rank, 0xFA, 0xD0, mark, 0xD0, mark]);
        }
        text.extend([0x3F, 0xFF]);
        let mut tokens = TextTokens::new(&text);
        let Some(Ok(TextToken::Insert(read))) = tokens.next() else {
            unreachable!("an insert opens the text");
        };
        let Some(TextInsert::Choice(choice)) = TextInsert::from_code(read) else {
            unreachable!("{code:#04x} is a choice");
        };
        let branches = choice.split(tokens.rest())?;
        let expected: Vec<_> = (0x10u8..)
            .zip(marks)
            .map(|(rank, &mark)| vec![rank, 0xFA, 0xD0, mark])
            .collect();
        assert_eq!(branches.texts(), expected, "{code:#04x}");
        assert_eq!(branches.rest, [0x3F, 0xFF]);
        for (rank, &mark) in marks.iter().enumerate() {
            let cut = 6 * rank + 5;
            let open = Err(FormatError::OpenChoice { mark });
            assert_eq!(choice.split(&tokens.rest()[..cut]), open, "{code:#04x}");
        }
    }
    Ok(())
}

#[derive(Debug, Default, PartialEq, Eq)]
struct Census {
    inserts: usize,
    choices: usize,
    open: Vec<(String, usize)>,
    unknown: Vec<u8>,
}

fn count_inserts(
    place: (&str, usize),
    message: &[u8],
    census: &mut Census,
) -> Result<(), FormatError> {
    let mut tokens = TextTokens::new(message);
    while let Some(token) = tokens.next() {
        let TextToken::Insert(code) = token? else {
            continue;
        };
        census.inserts += 1;
        match TextInsert::from_code(code) {
            None => census.unknown.push(code),
            Some(TextInsert::Choice(choice)) => {
                census.choices += 1;
                if choice.split(tokens.rest()).is_err() {
                    census.open.push((place.0.to_owned(), place.1));
                }
            }
            Some(_) => {}
        }
    }
    Ok(())
}

#[test]
#[ignore = "requires a EUR ROM in PLAYDQMJ1_ROM_EUR"]
fn every_insert_of_the_rom_is_known_and_nearly_every_choice_is_closed()
-> Result<(), Box<dyn std::error::Error>> {
    let bytes = rom::read_eur()?;
    let rom = Rom::parse(&bytes)?;
    let mut census = Census::default();
    for entry in rom.nitrofs().entries() {
        let Some((name, language)) = entry.path.rsplit_once(".bin") else {
            continue;
        };
        if language.len() != 1 || name == "TokugiMacroTbl" {
            continue;
        }
        let table = MessageTable::parse(rom.nitrofs().file_by_id(entry.file_id.into())?)?;
        let lists_codes = |at| name == "message0" && at == 1;
        for index in (0..table.len()).filter(|&at| !lists_codes(at)) {
            let message = table.raw(index).ok_or("message")?;
            count_inserts((&entry.path, index), message, &mut census)?;
        }
    }
    census.open.sort();
    let open = [108, 194].map(|index| ("message1.binS".to_owned(), index));
    let expected = Census {
        inserts: 10_897,
        choices: 1_058,
        open: open.to_vec(),
        unknown: vec![0x7F],
    };
    assert_eq!(census, expected);
    Ok(())
}
