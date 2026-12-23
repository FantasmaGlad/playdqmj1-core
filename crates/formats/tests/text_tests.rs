mod rom;

use std::collections::BTreeMap;

use playdqmj1_formats::text::{GLYPH_COUNT, MAX_MESSAGES};
use playdqmj1_formats::{
    FormatError, MessageSections, MessageTable, TextCommand, TextToken, TextTokens, decode_char,
    decode_string, encode_char, encode_string,
};
use playdqmj1_nds::{Arm9Table, Rom};

const ICONS: [u8; 40] = [
    0x76, 0x77, 0x81, 0x82, 0x84, 0x85, 0x86, 0x91, 0x9E, 0x9F, 0xA0, 0xA1, 0xA3, 0xA4, 0xA5, 0xA6,
    0xB2, 0xB3, 0xB4, 0xB5, 0xB6, 0xB7, 0xB8, 0xB9, 0xBA, 0xBB, 0xBC, 0xBD, 0xBE, 0xBF, 0xC0, 0xC1,
    0xC2, 0xC3, 0xC4, 0xC5, 0xC6, 0xC7, 0xC8, 0xCF,
];

#[test]
fn round_trips_multi5_dqmj1_text() -> Result<(), FormatError> {
    let sample = "Banque Dépôt! 123-abc";
    let encoded = encode_string(sample);
    assert_eq!(
        encoded.map(|bytes| decode_string(&bytes)).as_deref(),
        Some(sample)
    );
    let table = MessageTable::parse(&[
        0x11, 0x33, 0x30, 0x28, 0xFF, 0x0C, 0x25, 0x32, 0x35, 0x39, 0x29, 0xFF,
    ])?;
    assert_eq!(table.len(), 2);
    assert_eq!(table.decode(0).as_deref(), Some("Gold"));
    assert_eq!(table.decode(1).as_deref(), Some("Banque"));
    Ok(())
}

#[test]
fn every_sign_of_the_fonts_is_a_character_or_an_icon() {
    let icons: Vec<u8> = (0..=0xCF)
        .filter(|&byte| decode_char(byte).is_none())
        .collect();
    assert_eq!(icons, ICONS);
    let commands = (0xD0..=0xFF).filter(|&byte| decode_char(byte).is_some());
    assert_eq!(commands.collect::<Vec<u8>>(), [0xFE]);
    let accents: String = (0x3F..=0x71).filter_map(decode_char).collect();
    assert_eq!(
        accents,
        "ÀÁÂÄÇÈÉÊËÌÍÎÏÑÒÓÔÖŒÙÚÛÜàáâäçèéêëìíîïñòóôöœùúûüß¿¡!?"
    );
    assert_eq!(
        decode_string(&[0x9A, 0x9B, 0x9C, 0xA2, 0xAC, 0xB0, 0xB1, 0xCC, 0xCD, 0xFE]),
        "‘’'·.:„-,\n"
    );
}

#[test]
fn a_repeated_sign_is_written_with_its_usual_code() {
    let mut variants = Vec::new();
    for byte in 0..=u8::MAX {
        let Some(ch) = decode_char(byte) else {
            continue;
        };
        let usual = encode_char(ch);
        assert_eq!(usual.and_then(decode_char), Some(ch));
        if usual != Some(byte) {
            variants.push((byte, usual));
        }
    }
    assert_eq!(
        variants,
        [
            (0x95, Some(0xB0)),
            (0xAA, Some(0x97)),
            (0xC9, Some(0x70)),
            (0xCE, Some(0x71)),
        ]
    );
    assert_eq!(encode_char('{'), None);
    assert_eq!(encode_char(char::REPLACEMENT_CHARACTER), None);
}

#[test]
fn commands_take_their_arguments_out_of_the_text() -> Result<(), FormatError> {
    let message = [
        0x0B, 0xD0, 0x01, 0xF5, 0xB2, 0xFA, 0x0A, 0x00, 0xE8, 0x02, 0x03, 0xFB, 0xFE, 0xFF, 0x0B,
    ];
    let tokens = TextTokens::new(&message).collect::<Result<Vec<_>, _>>()?;
    let delay = tokens.iter().find_map(|token| match token {
        TextToken::Command(command) if command.code() == TextCommand::DELAY => {
            Some(command.arguments().to_vec())
        }
        _ => None,
    });
    assert_eq!(delay, Some(vec![0x0A, 0x00]));
    assert_eq!(
        tokens[..4],
        [
            TextToken::Glyph(0x0B),
            TextToken::Insert(1),
            TextToken::PlayerName,
            TextToken::Glyph(0xB2),
        ]
    );
    assert_eq!(tokens.len(), 8);
    assert_eq!(
        decode_string(&message),
        "A{d0:01}{f5}{b2}{fa:0a00}{e8:0203}{fb}\n"
    );
    Ok(())
}

#[test]
fn a_command_cut_before_its_arguments_is_an_error() {
    for (message, code, expected, actual) in [
        (&[0x0B, 0xD0][..], 0xD0, 1, 0),
        (&[0xFA, 0x01], 0xFA, 2, 1),
        (&[0xE8], 0xE8, 2, 0),
    ] {
        let error = FormatError::TruncatedCommand {
            code,
            expected,
            actual,
        };
        let mut tokens = TextTokens::new(message);
        assert_eq!(
            tokens.find_map(Result::err).as_ref(),
            Some(&error),
            "{message:02x?}"
        );
        assert_eq!(tokens.next(), None);
        assert!(decode_string(message).ends_with(&format!("{{{error}}}")));
    }
}

#[test]
fn sections_split_the_messages_by_their_counts() -> Result<(), FormatError> {
    let data = [1, 0xFF, 2, 0xFF, 3, 0xFF, 0xFF];
    let sections = MessageSections::parse(&data, &[1, 0, 0, 0, 3, 0])?;
    assert_eq!(sections.section_count(), 3);
    let counts = [0, 1, 2, 3].map(|section| sections.message_count(section));
    assert_eq!(counts, [Some(1), Some(0), Some(3), None]);
    assert_eq!(sections.raw(0, 0), Some(&[1][..]));
    assert_eq!(sections.raw(0, 1), None);
    assert_eq!(sections.raw(1, 0), None);
    assert_eq!(sections.raw(2, 0), Some(&[2][..]));
    assert_eq!(sections.raw(2, 2), Some(&[][..]));
    assert_eq!(sections.raw(2, 3), None);
    assert_eq!(sections.raw(2, usize::MAX), None);
    assert_eq!(sections.raw(usize::MAX, 0), None);
    let first = sections.tokens(2, 1).and_then(|mut tokens| tokens.next());
    assert_eq!(first, Some(Ok(TextToken::Glyph(3))));
    let short = MessageSections::parse(&data, &[2, 0, 9, 0])?;
    assert_eq!(short.message_count(1), Some(2));
    assert_eq!(short.raw(1, 1), Some(&[][..]));
    assert_eq!(short.raw(1, 2), None);
    for (counts, declared) in [([5, 0, 1, 0], 6), ([1, 0, 1, 0], 2)] {
        assert_eq!(
            MessageSections::parse(&data, &counts),
            Err(FormatError::InvalidRecordCount {
                table: "message sections",
                declared,
                actual: 4,
            })
        );
    }
    assert_eq!(
        MessageSections::parse(&data, &[3, 0]),
        Err(FormatError::InvalidRecordCount {
            table: "message sections",
            declared: 3,
            actual: 4,
        })
    );
    assert!(matches!(
        MessageSections::parse(&data, &[4]),
        Err(FormatError::InvalidAlignment { size: 1, .. })
    ));
    assert!(matches!(
        MessageSections::parse(&data, &[0; 514]),
        Err(FormatError::TooManyRecords { count: 257, .. })
    ));
    Ok(())
}

#[derive(Debug, Default, PartialEq, Eq)]
struct Census {
    files: usize,
    messages: usize,
    characters: usize,
    icons: usize,
    commands: usize,
}

fn count_messages(data: &[u8], census: &mut Census) -> Result<(), FormatError> {
    let table = MessageTable::parse(data)?;
    census.files += 1;
    census.messages += table.len();
    for token in (0..table.len()).filter_map(|at| table.tokens(at)).flatten() {
        match token? {
            TextToken::Glyph(code) if decode_char(code).is_some() => census.characters += 1,
            TextToken::Glyph(code) => {
                assert!(ICONS.contains(&code) && usize::from(code) < GLYPH_COUNT);
                census.icons += 1;
            }
            _ => census.commands += 1,
        }
    }
    Ok(())
}

#[test]
#[ignore = "requires a EUR ROM in PLAYDQMJ1_ROM_EUR"]
fn every_message_of_the_rom_is_read_without_an_unknown_sign()
-> Result<(), Box<dyn std::error::Error>> {
    let bytes = rom::read_eur()?;
    let rom = Rom::parse(&bytes)?;
    let files = rom.nitrofs();
    let mut languages = BTreeMap::<&str, Census>::new();
    for entry in files.entries() {
        let Some((name, language)) = entry.path.rsplit_once(".bin") else {
            continue;
        };
        if language.len() == 1 && name != "TokugiMacroTbl" {
            let census = languages.entry(language).or_default();
            count_messages(files.file_by_id(usize::from(entry.file_id))?, census)?;
        }
    }
    let summary = languages.iter().map(|(language, census)| {
        let signs = [census.characters, census.icons, census.commands];
        (*language, census.files, census.messages, signs)
    });
    assert_eq!(
        summary.collect::<Vec<_>>(),
        [
            ("D", 49, 13_012, [187_631, 482, 7_943]),
            ("E", 50, 12_909, [164_870, 486, 6_753]),
            ("F", 49, 13_020, [180_801, 483, 7_276]),
            ("I", 49, 13_042, [191_131, 485, 7_620]),
            ("S", 49, 13_010, [181_570, 485, 8_199]),
        ]
    );
    Ok(())
}

#[test]
#[ignore = "requires a EUR ROM in PLAYDQMJ1_ROM_EUR"]
fn the_messages_of_a_battle_follow_the_sections_of_the_rom()
-> Result<(), Box<dyn std::error::Error>> {
    let bytes = rom::read_eur()?;
    let rom = Rom::parse(&bytes)?;
    let counts = |ram_address, len| rom.arm9_table(Arm9Table { ram_address, len });
    let battle = counts(0x0207_5C68, 24)?;
    let names = counts(0x0207_5BC4, 54)?;
    for language in ["E", "F", "D", "I", "S"] {
        let file = |name: &str| {
            let path = format!("{name}.bin{language}");
            rom.nitrofs().file_by_path(&path).ok_or(path)
        };
        let messages = MessageSections::parse(file("message1")??, battle)?;
        let lengths = (0..messages.section_count()).filter_map(|at| messages.message_count(at));
        assert_eq!(
            lengths.collect::<Vec<_>>(),
            [64, 16, 512, 5, 128, 20, 16, 7, 9, 19, 32, 5]
        );
        let names = MessageSections::parse(file("message0")??, names)?;
        assert_eq!(names.section_count(), 27);
        assert_eq!(names.message_count(11), Some(256));
        let held = if language == "S" { 32 } else { 38 };
        assert_eq!(names.message_count(26), Some(held));
    }
    Ok(())
}

#[test]
fn the_symbols_of_the_fonts_keep_their_codes() {
    let symbols: Vec<u8> = (0x72..=0xCE).collect();
    assert_eq!(
        decode_string(&symbols),
        concat!(
            "←↑→↓{76}{77}※△▲▽▼□■○●{81}{82}°{84}{85}{86}+=/⇔⇒ⅠⅡⅢⅤⅩ{91};®ª:—“”\"‘’'~",
            "{9e}{9f}{a0}{a1}·{a3}{a4}{a5}{a6}*()“%.&©×:„{b2}{b3}{b4}{b5}{b6}{b7}{b8}",
            "{b9}{ba}{bb}{bc}{bd}{be}{bf}{c0}{c1}{c2}{c3}{c4}{c5}{c6}{c7}{c8}!»«-,?",
        )
    );
}

#[test]
fn each_command_takes_the_arguments_the_game_reads() -> Result<(), FormatError> {
    let one = [0xD0, 0xE0, 0xE5, 0xE6, 0xE7, 0xF0, 0xF9];
    let two = [0xE8, 0xF4, 0xFA];
    for code in 0xD0..=0xFE {
        let count = usize::from(one.contains(&code)) + 2 * usize::from(two.contains(&code));
        let message = [code, 1, 2, 3];
        let tokens = TextTokens::new(&message).collect::<Result<Vec<_>, _>>()?;
        let left: Vec<_> = message[1 + count..]
            .iter()
            .map(|&sign| TextToken::Glyph(sign))
            .collect();
        assert_eq!(tokens[1..], left, "{code:#04x}");
        if let TextToken::Command(command) = tokens[0] {
            assert_eq!(command.code(), code);
            assert_eq!(command.arguments(), &message[1..=count]);
        }
    }
    assert_eq!(TextTokens::new(&[0xFF, 1, 2]).next(), None);
    Ok(())
}

#[test]
fn a_file_holds_a_bounded_number_of_messages() {
    let full = vec![0xFF; MAX_MESSAGES];
    assert_eq!(
        MessageTable::parse(&full).map(|table| table.len()),
        Ok(MAX_MESSAGES)
    );
    for last in [0xFF, 0x0B] {
        let mut crowded = full.clone();
        crowded.push(last);
        assert_eq!(
            MessageTable::parse(&crowded),
            Err(FormatError::TooManyRecords {
                table: "message_table",
                count: MAX_MESSAGES + 1,
                max: MAX_MESSAGES,
            }),
            "{last:#04x}"
        );
    }
}
