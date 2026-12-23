mod rom;

use playdqmj1_formats::text::insert::{Article, BareName, Condition, NameForm, Named, ReadyName};
use playdqmj1_formats::{FormatError, MessageTable, TextInsert, TextToken, TextTokens};
use playdqmj1_nds::Rom;

const CODES_OF_THE_GAME: u64 = 0x9908_33b0_8a68_d42c;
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

type Meaning = (u8, u32, [u8; 5]);

fn marks_of(code: u8) -> [u8; 3] {
    let mut marks = [0; 3];
    if let Some((_, known)) = CHOICES.iter().find(|(choice, _)| *choice == code) {
        marks[..known.len()].copy_from_slice(known);
    }
    marks
}

const fn address_of(name: ReadyName) -> u32 {
    match name {
        ReadyName::Actor => 0x0218_20FC,
        ReadyName::Target => 0x0218_211C,
        ReadyName::Item => 0x0218_218C,
        ReadyName::Species => 0x0218_216C,
        ReadyName::Player => 0x0209_9E04,
        ReadyName::Other => 0x0218_213C,
    }
}

fn name_means(form: NameForm) -> Meaning {
    let address = match form.named {
        Named::Item => address_of(ReadyName::Item),
        Named::Species => address_of(ReadyName::Species),
        Named::Actor => address_of(ReadyName::Actor),
        Named::Target => address_of(ReadyName::Target),
        Named::Action => 0x0218_20DC,
    };
    let article = match form.article {
        Article::Absent => 0,
        Article::Definite => 1,
        Article::Indefinite => 2,
        Article::AfterDefinite => 3,
        Article::AfterIndefinite => 4,
    };
    let case = form.case.unwrap_or(u8::MAX);
    (4, address, [article, u8::from(form.plural), case, 0, 0])
}

const fn condition_means(condition: Condition) -> (u32, [u8; 2]) {
    match condition {
        Condition::AmountIsOne(0) => (0x0218_1FFC, [3, 2]),
        Condition::AmountIsOne(_) => (0x0218_201C, [3, 2]),
        Condition::AmountIsOneManyOrNone => (0x0218_1FFC, [3, 3]),
        Condition::EndsWithS(name) => (address_of(name), [1, 0]),
        Condition::StartsWithVowel(BareName::Actor) => (0x0218_1F94, [2, 0]),
        Condition::StartsWithVowel(BareName::Target) => (0x0218_1FB8, [2, 0]),
        Condition::StartsWithVowel(BareName::Next) => (0, [0, 0]),
        Condition::GenderOf(Named::Item) => (0x0207_8320, [0x38, 0]),
        Condition::GenderOf(Named::Species) => (0x0207_8322, [0x60, 0]),
        Condition::GenderOf(Named::Actor) => (0x0218_1FB6, [0, 0]),
        Condition::GenderOf(Named::Target) => (0x0218_1FD8, [0x60, 0]),
        Condition::GenderOf(Named::Action) => (0x0218_1F92, [0, 0]),
        Condition::ItemIsPlural => (0x0207_8320, [0x3D, 0]),
        Condition::ActorIsOwnMonster => (0x0218_1F8D, [0, 0b0001]),
        Condition::TargetsDiffer => (0x0218_1F8E, [0, 0b1111_0000]),
        Condition::TargetIsAlly => (0x0218_1F8E, [0, 0b0011_0011]),
        Condition::TargetIsAlone => (0x0218_1F8E, [0, 0b0101_0101]),
        Condition::TargetHasName => (0x0218_1F8E, [0, 0b1011_1011]),
    }
}

fn meaning(code: u8) -> Meaning {
    let ending = 0x0218_214C;
    match TextInsert::from_code(code) {
        None => (0, 0, [0; 5]),
        Some(TextInsert::CapitalNext) => (1, 0, [0; 5]),
        Some(TextInsert::Tactic) => (2, ending, [0x18, 0, 0, 0, 0]),
        Some(TextInsert::SkillGroup) => (2, ending, [0x19, 0, 0, 0, 0]),
        Some(TextInsert::WordEnding(kind)) => (3, ending, [kind, 0, 0, 0, 0]),
        Some(TextInsert::Name(form)) => name_means(form),
        Some(TextInsert::ReadyName(name)) => (4, address_of(name), [0; 5]),
        Some(TextInsert::Amount(rank)) => (4, 0x0218_1FFC + u32::from(rank) * 0x20, [0; 5]),
        Some(TextInsert::Count(rank)) => (4, 0x0218_205C + u32::from(rank) * 8, [0; 5]),
        Some(TextInsert::Choice(choice)) => {
            let (address, [kind, outcomes]) = condition_means(choice.condition);
            let [first, second, third] = marks_of(code);
            (5, address, [kind, outcomes, first, second, third])
        }
        Some(TextInsert::Mark(mark)) => (6, 0, [mark, 0, 0, 0, 0]),
    }
}

#[test]
fn every_code_means_what_the_game_makes_of_it() {
    let mut digest = 0xcbf2_9ce4_8422_2325u64;
    for code in 0..=u8::MAX {
        let (kind, address, details) = meaning(code);
        let bytes = [code, kind].into_iter().chain(address.to_le_bytes());
        for byte in bytes.chain(details) {
            digest = (digest ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
        }
    }
    assert_eq!(digest, CODES_OF_THE_GAME);
}

#[test]
fn a_choice_splits_the_text_at_its_marks() {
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
        let branches = choice.split(tokens.rest());
        let expected: Vec<_> = (0x10u8..)
            .zip(marks)
            .map(|(rank, &mark)| vec![rank, 0xFA, 0xD0, mark])
            .collect();
        assert_eq!(branches.texts(), expected, "{code:#04x}");
        assert_eq!(branches.rest, [0x3F, 0xFF]);
        assert_eq!(branches.missing_mark, None);
        for (rank, &mark) in marks.iter().enumerate() {
            let after = &tokens.rest()[..6 * rank + 5];
            let open = choice.split(after);
            assert_eq!(open.texts(), &expected[..rank], "{code:#04x}");
            assert_eq!(open.rest, &after[6 * rank..]);
            assert_eq!(open.missing_mark, Some(mark));
        }
    }
}

type OpenChoice = (String, usize, usize, u8);

#[derive(Debug, Default, PartialEq, Eq)]
struct Census {
    inserts: usize,
    choices: usize,
    open: Vec<OpenChoice>,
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
                let branches = choice.split(tokens.rest());
                let closed = branches.texts().iter().map(|text| text.len() + 2);
                let closed = closed.sum::<usize>();
                assert_eq!(&tokens.rest()[closed..], branches.rest);
                if let Some(mark) = branches.missing_mark {
                    let texts = branches.texts().len();
                    let open = (place.0.to_owned(), place.1, texts, mark);
                    census.open.push(open);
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
    let open = [(108, 0x5F), (194, 0x45)];
    let open = open.map(|(index, mark)| ("message1.binS".to_owned(), index, 1, mark));
    let expected = Census {
        inserts: 10_897,
        choices: 1_058,
        open: open.to_vec(),
        unknown: vec![0x7F],
    };
    assert_eq!(census, expected);
    Ok(())
}
