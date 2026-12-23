mod rom;

use playdqmj1_formats::FormatError;
use playdqmj1_formats::audio::Sdat;
use playdqmj1_formats::audio::sseq::{
    Argument, Command, Control, Instruction, LONGEST_LENGTH, Operation, Script, Sseq,
};
use playdqmj1_nds::Rom;

const fn set(control: Control, value: i32) -> Command {
    Command::Set {
        control,
        value: Argument::Value(value),
    }
}

const fn wait(steps: i32) -> Command {
    Command::Wait(Argument::Value(steps))
}

fn read(bytes: &[u8]) -> Result<(Instruction, usize), FormatError> {
    Instruction::read(bytes)
}

fn commands() -> Vec<(&'static [u8], Command)> {
    vec![
        (
            &[60, 100, 0x81, 0x00],
            Command::Note {
                key: 60,
                velocity: 100,
                length: Argument::Value(128),
            },
        ),
        (
            &[0xA0, 61, 90, 1, 0, 0xFF, 0xFF],
            Command::Note {
                key: 61,
                velocity: 90,
                length: Argument::Random { low: 1, high: -1 },
            },
        ),
        (&[0x80, 48], wait(48)),
        (&[0x80, 0xFF, 0xFF, 0xFF, 0x7F], wait(LONGEST_LENGTH)),
        (&[0x81, 0x82, 3], Command::Program(Argument::Value(259))),
        (&[0xA1, 0x81, 7], Command::Program(Argument::Variable(7))),
        (
            &[0x93, 2, 1, 2, 3],
            Command::OpenTrack {
                track: 2,
                target: 0x03_0201,
            },
        ),
        (&[0x94, 0xFF, 0xFF, 0xFF], Command::Jump(0xFF_FFFF)),
        (&[0x95, 9, 0, 0], Command::Call(9)),
        (
            &[0xB3, 4, 0xFE, 0xFF],
            Command::Compute {
                operation: Operation::Multiply,
                variable: 4,
                value: Argument::Value(-2),
            },
        ),
        (&[0xC0, 0xFF], set(Control::Pan, 255)),
        (&[0xC3, 0xF4], set(Control::Transpose, -12)),
        (&[0xC4, 0x80], set(Control::Bend, -128)),
        (
            &[0xA0, 0xC4, 0x9C, 0xFF, 100, 0],
            Command::Set {
                control: Control::Bend,
                value: Argument::Random {
                    low: -100,
                    high: 100,
                },
            },
        ),
        (&[0xD4, 0], set(Control::Repeat, 0)),
        (&[0xE1, 0xFF, 0xFF], set(Control::Tempo, 65_535)),
        (&[0xE3, 0, 0x80], set(Control::Sweep, -32_768)),
        (&[0xFC], Command::Repeat),
        (&[0xFD], Command::Return),
        (&[0xFF], Command::End),
    ]
}

#[test]
fn each_command_is_read_and_written_with_the_same_bytes() -> Result<(), FormatError> {
    for (bytes, command) in commands() {
        for conditional in [false, true] {
            let prefix: &[u8] = if conditional { &[0xA2] } else { &[] };
            let bytes = [prefix, bytes].concat();
            let instruction = Instruction {
                conditional,
                command,
            };
            assert_eq!(read(&bytes)?, (instruction, bytes.len()), "{bytes:02x?}");
            let mut written = Vec::new();
            instruction.write(&mut written)?;
            assert_eq!(written, bytes);
        }
    }
    Ok(())
}

#[test]
fn every_code_of_a_control_and_of_an_operation_names_it() {
    let controls = (0..=u8::MAX).filter_map(|code| Some((code, Control::from_code(code)?)));
    let mut found = 0;
    for (code, control) in controls {
        assert_eq!(control.code(), code);
        found += 1;
    }
    assert_eq!(found, 26);
    let operations = (0..=u8::MAX).filter_map(|code| Some((code, Operation::from_code(code)?)));
    let mut found = 0;
    for (code, operation) in operations {
        assert_eq!(operation.code(), code);
        found += 1;
    }
    assert_eq!(found, 13);
}

#[test]
fn a_command_cut_short_is_refused() {
    for (bytes, _) in commands() {
        for len in 0..bytes.len() {
            let cut = read(&bytes[..len]);
            assert!(
                matches!(cut, Err(FormatError::Truncated { .. })),
                "{:02x?}: {cut:?}",
                &bytes[..len]
            );
        }
    }
}

#[test]
fn a_command_without_meaning_is_refused() {
    let unknown = |kind| {
        Err(FormatError::UnknownRecord {
            table: "SSEQ",
            kind,
        })
    };
    for code in [0x82, 0x8F, 0x90, 0x96, 0xA3, 0xB7, 0xD6, 0xE2, 0xF0, 0xFE] {
        assert_eq!(read(&[code, 0, 0, 0, 0]), unknown(u32::from(code)));
    }
    for code in [0x93, 0x94, 0x95, 0xFC, 0xFD, 0xFF, 0xA0, 0xA1, 0xA2] {
        for prefix in [0xA0, 0xA1] {
            assert_eq!(read(&[prefix, code, 0, 0, 0, 0]), unknown(u32::from(code)));
        }
    }
}

#[test]
fn a_length_has_one_spelling_of_four_bytes_at_most() {
    let refused = |value| Err(FormatError::InvalidArgument { code: 0x80, value });
    assert_eq!(read(&[0x80, 0x80, 0x05]), refused(0));
    let too_long = [0x80, 0xFF, 0xFF, 0xFF, 0xFF, 0x7F];
    assert_eq!(read(&too_long), refused(LONGEST_LENGTH));
}

#[test]
fn a_value_that_does_not_fit_its_command_is_refused_and_writes_nothing() {
    let note = |key| Command::Note {
        key,
        velocity: 1,
        length: Argument::Value(1),
    };
    for (command, code, value) in [
        (wait(-1), 0x80, -1),
        (wait(LONGEST_LENGTH + 1), 0x80, LONGEST_LENGTH + 1),
        (set(Control::Pan, 256), 0xC0, 256),
        (set(Control::Bend, 128), 0xC4, 128),
        (set(Control::Tempo, 65_536), 0xE1, 65_536),
        (set(Control::Sweep, -32_769), 0xE3, -32_769),
        (Command::Jump(0x0100_0000), 0x94, 0x0100_0000),
        (note(128), 0, 128),
    ] {
        let mut out = vec![7];
        let refused = Err(FormatError::InvalidArgument { code, value });
        assert_eq!(Instruction::from(command).write(&mut out), refused);
        assert_eq!(out, [7]);
    }
}

#[test]
fn a_script_keeps_its_reservation_its_places_and_its_padding() -> Result<(), FormatError> {
    let bytecode = [0xFE, 3, 0, 0x80, 48, 0xFF, 0, 0];
    let script = Script::read(&bytecode)?;
    assert_eq!(script.reserved_tracks, Some(3));
    assert_eq!(Script::reservation(3), bytecode[..3]);
    let places: Vec<u32> = script.instructions.iter().map(|(at, _)| *at).collect();
    assert_eq!(places, [3, 5]);
    assert_eq!(script.to_bytecode()?, bytecode);
    assert_eq!(Script::read(&[0xFF])?.to_bytecode()?, [0xFF, 0, 0, 0]);
    assert!(Script::read(&[0xFF, 0, 0]).is_err());
    assert!(Script::read(&[0xFF, 0xFF, 0, 1]).is_err());
    Ok(())
}

#[test]
#[ignore = "requires a EUR ROM in PLAYDQMJ1_ROM_EUR"]
fn every_sequence_of_the_game_is_written_with_its_own_bytes()
-> Result<(), Box<dyn std::error::Error>> {
    let bytes = rom::read_eur()?;
    let rom = Rom::parse(&bytes)?;
    let archive = rom
        .nitrofs()
        .file_by_path(rom.profile().sdat_path)
        .ok_or("the ROM has no sound archive")??;
    let sounds = Sdat::parse(archive)?;
    let mut written = 0;
    for info in sounds.sequences().iter().flatten() {
        let file = sounds.file_data(info.file_id)?;
        let sequence = Sseq::parse(file)?;
        let script = Script::read(sequence.bytecode())?;
        let bytecode = script.to_bytecode()?;
        assert_eq!(bytecode, sequence.bytecode(), "file {}", info.file_id);
        let again = Sseq::new(sequence.version, &bytecode).to_bytes()?;
        assert_eq!(again, file, "file {}", info.file_id);
        written += 1;
    }
    assert_eq!(written, 180);
    Ok(())
}
