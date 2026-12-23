#![no_main]

use std::fmt::Write as _;
use std::hint::black_box;

use libfuzzer_sys::fuzz_target;
use playdqmj1_core::formats::text::TEXT_END;
use playdqmj1_core::formats::{
    FormatError, MessageSections, MessageTable, TextInsert, TextToken, TextTokens, decode_char,
    decode_string, encode_char, encode_string,
};

fn fuzz_signs(data: &[u8]) {
    let signs: String = data.iter().filter_map(|&byte| decode_char(byte)).collect();
    let encoded = encode_string(&signs);
    assert_eq!(encoded.map(|bytes| decode_string(&bytes)), Some(signs));
    black_box(encode_string(&String::from_utf8_lossy(data)));
    for &byte in data {
        let usual = decode_char(byte).and_then(encode_char);
        assert_eq!(usual.and_then(decode_char), decode_char(byte));
    }
}

fn token_bytes(token: TextToken) -> Vec<u8> {
    match token {
        TextToken::Glyph(code) => vec![code],
        TextToken::LineBreak => vec![0xFE],
        TextToken::Insert(slot) => vec![0xD0, slot],
        TextToken::PlayerName => vec![0xF5],
        TextToken::Command(command) => {
            let mut bytes = vec![command.code()];
            bytes.extend_from_slice(command.arguments());
            bytes
        }
    }
}

fn fuzz_tokens(data: &[u8]) {
    let message = data.split(|&byte| byte == TEXT_END).next().unwrap_or(data);
    let mut read = Vec::new();
    let mut shown = String::new();
    let mut fault = None;
    for token in TextTokens::new(message) {
        assert_eq!(fault, None);
        match token {
            Ok(token) => {
                read.extend(token_bytes(token));
                let _ = write!(&mut shown, "{token}");
            }
            Err(error) => {
                let _ = write!(&mut shown, "{{{error}}}");
                fault = Some(error);
            }
        }
    }
    assert_eq!(decode_string(message), shown);
    let rest = message.strip_prefix(&read[..]);
    match fault {
        None => assert_eq!(rest, Some(&[][..])),
        Some(FormatError::TruncatedCommand {
            code,
            expected,
            actual,
        }) => {
            assert!(actual < expected);
            let cut = rest.and_then(|rest| rest.split_first());
            let cut = cut.map(|(&code, rest)| (code, rest.len()));
            assert_eq!(cut, Some((code, actual)));
        }
        Some(error) => unreachable!("{error}"),
    }
}

fn fuzz_choices(data: &[u8]) {
    let message = data.split(|&byte| byte == TEXT_END).next().unwrap_or(data);
    let mut tokens = TextTokens::new(message);
    while let Some(Ok(token)) = tokens.next() {
        let TextToken::Insert(code) = token else {
            continue;
        };
        let Some(TextInsert::Choice(choice)) = TextInsert::from_code(code) else {
            continue;
        };
        let after = tokens.rest();
        match choice.split(after) {
            Ok(branches) => {
                assert!((2..=3).contains(&branches.texts().len()));
                let mut left = after;
                for text in branches.texts() {
                    let mark = left.strip_prefix(*text).and_then(|cut| {
                        let ([0xD0, mark], rest) = cut.split_first_chunk()? else {
                            return None;
                        };
                        left = rest;
                        TextInsert::from_code(*mark)
                    });
                    assert!(matches!(mark, Some(TextInsert::Mark(_))));
                }
                assert_eq!(left, branches.rest);
            }
            Err(FormatError::OpenChoice { mark }) => {
                let kind = TextInsert::from_code(mark);
                assert!(matches!(kind, Some(TextInsert::Mark(_))));
                if TextTokens::new(after).all(|token| token.is_ok()) {
                    let closed = [after, &[0xD0, mark]].concat();
                    let still = Err(FormatError::OpenChoice { mark });
                    assert_ne!(choice.split(&closed), still);
                }
            }
            Err(error) => unreachable!("{error}"),
        }
    }
}

fn fuzz_table(data: &[u8]) {
    let Ok(table) = MessageTable::parse(data) else {
        return;
    };
    let mut messages: Vec<_> = data.split(|&byte| byte == TEXT_END).collect();
    messages.pop_if(|last| last.is_empty());
    let parsed: Vec<_> = (0..table.len()).filter_map(|at| table.raw(at)).collect();
    assert_eq!(parsed, messages);
    for index in [0, table.len() / 2, table.len(), usize::MAX] {
        let written = messages.get(index).map(|raw| decode_string(raw));
        assert_eq!(table.decode(index), written);
    }
}

fn fuzz_sections(counts: &[u8], data: &[u8]) {
    let Ok(sections) = MessageSections::parse(data, counts) else {
        return;
    };
    let table = MessageTable::parse(data).ok();
    let mut position = 0;
    for section in 0..sections.section_count() {
        let count = sections.message_count(section).unwrap_or(usize::MAX);
        for index in 0..count {
            let message = table.as_ref().and_then(|table| table.raw(position));
            assert!(message.is_some());
            assert_eq!(sections.raw(section, index), message);
            position += 1;
        }
        assert_eq!(sections.raw(section, count), None);
    }
    assert_eq!(table.map(|table| table.len()), Some(position));
    assert_eq!(sections.message_count(sections.section_count()), None);
}

fuzz_target!(|data: &[u8]| {
    let Some((&len, body)) = data.split_first() else {
        return;
    };
    let (counts, body) = body.split_at(usize::from(len & 7).min(body.len()));
    fuzz_signs(body);
    fuzz_tokens(body);
    fuzz_choices(body);
    fuzz_table(body);
    fuzz_sections(counts, body);
});
