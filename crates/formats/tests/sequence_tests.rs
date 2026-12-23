mod rom;

use playdqmj1_formats::FormatError;
use playdqmj1_formats::audio::Sdat;
use playdqmj1_formats::audio::sseq::{
    Argument, Command, Control, Instruction, LONGEST_LENGTH, Operation, Script, SequenceError, Sseq,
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

const CONTROLS: [(u8, Control, &[u8], i32); 26] = [
    (0xC0, Control::Pan, &[0xFF], 255),
    (0xC1, Control::Volume, &[0xFF], 255),
    (0xC2, Control::PlayerVolume, &[0xFF], 255),
    (0xC3, Control::Transpose, &[0xFF], -1),
    (0xC4, Control::Bend, &[0xFF], -1),
    (0xC5, Control::BendRange, &[0xFF], 255),
    (0xC6, Control::Priority, &[0xFF], 255),
    (0xC7, Control::NotesWait, &[0xFF], 255),
    (0xC8, Control::Tie, &[0xFF], 255),
    (0xC9, Control::PortamentoKey, &[0xFF], 255),
    (0xCA, Control::ModulationDepth, &[0xFF], 255),
    (0xCB, Control::ModulationSpeed, &[0xFF], 255),
    (0xCC, Control::ModulationTarget, &[0xFF], 255),
    (0xCD, Control::ModulationRange, &[0xFF], 255),
    (0xCE, Control::Portamento, &[0xFF], 255),
    (0xCF, Control::PortamentoTime, &[0xFF], 255),
    (0xD0, Control::Attack, &[0xFF], 255),
    (0xD1, Control::Decay, &[0xFF], 255),
    (0xD2, Control::Sustain, &[0xFF], 255),
    (0xD3, Control::Release, &[0xFF], 255),
    (0xD4, Control::Repeat, &[0xFF], 255),
    (0xD5, Control::Expression, &[0xFF], 255),
    (0xD7, Control::Mute, &[0xFF], 255),
    (0xE0, Control::ModulationDelay, &[0xFE, 0xFF], 65_534),
    (0xE1, Control::Tempo, &[0xFE, 0xFF], 65_534),
    (0xE3, Control::Sweep, &[0xFE, 0xFF], -2),
];

const OPERATIONS: [(u8, Operation); 13] = [
    (0xB0, Operation::Assign),
    (0xB1, Operation::Add),
    (0xB2, Operation::Subtract),
    (0xB3, Operation::Multiply),
    (0xB4, Operation::Divide),
    (0xB5, Operation::Shift),
    (0xB6, Operation::Draw),
    (0xB8, Operation::IsEqual),
    (0xB9, Operation::IsAtLeast),
    (0xBA, Operation::IsAbove),
    (0xBB, Operation::IsAtMost),
    (0xBC, Operation::IsBelow),
    (0xBD, Operation::Differs),
];

#[test]
fn every_code_of_the_console_has_its_name_and_its_sign() -> Result<(), FormatError> {
    for (code, control, argument, value) in CONTROLS {
        let bytes = [&[code], argument].concat();
        let expected = Instruction::from(set(control, value));
        assert_eq!(read(&bytes)?, (expected, bytes.len()), "{code:#04x}");
        assert_eq!(control.code(), code);
    }
    for (code, operation) in OPERATIONS {
        let command = Command::Compute {
            operation,
            variable: 7,
            value: Argument::Value(-2),
        };
        let expected = Instruction::from(command);
        assert_eq!(read(&[code, 7, 0xFE, 0xFF])?, (expected, 4), "{code:#04x}");
        assert_eq!(operation.code(), code);
    }
    let named =
        |code: &u8| Control::from_code(*code).is_some() || Operation::from_code(*code).is_some();
    assert_eq!((0..=u8::MAX).filter(named).count(), 39);
    Ok(())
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
    let refused = Err(FormatError::Sequence(SequenceError::LongLength {
        code: 0x80,
    }));
    assert_eq!(read(&[0x80, 0x80, 0x05]), refused);
    let too_long = [0x80, 0xFF, 0xFF, 0xFF, 0xFF, 0x7F];
    assert_eq!(read(&too_long), refused);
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
        (wait(LONGEST_LENGTH + 1), 0x80, 0x1000_0000),
        (set(Control::Pan, 256), 0xC0, 256),
        (set(Control::Bend, 128), 0xC4, 128),
        (set(Control::Tempo, 65_536), 0xE1, 65_536),
        (set(Control::Sweep, -32_769), 0xE3, -32_769),
        (Command::Jump(0x0100_0000), 0x94, 0x0100_0000),
        (note(128), 128, 128),
        (Command::Jump(u32::MAX), 0x94, i64::from(u32::MAX)),
    ] {
        let mut out = vec![7];
        let refused = Err(FormatError::Sequence(SequenceError::InvalidArgument {
            code,
            value,
        }));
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

fn script(instructions: &[(u32, Command)]) -> Script {
    let instructions = instructions.iter();
    Script {
        reserved_tracks: None,
        instructions: instructions.map(|(at, c)| (*at, (*c).into())).collect(),
    }
}

#[test]
fn a_command_that_moved_is_not_written_at_another_place() -> Result<(), FormatError> {
    let mut song = Script::read(&[0x94, 4, 0, 0, 0x80, 48, 0xFF])?;
    song.instructions
        .insert(1, (4, set(Control::Tempo, 120).into()));
    let moved = Err(FormatError::Sequence(SequenceError::MisplacedCommand {
        recorded: 4,
        written: 7,
    }));
    assert_eq!(song.to_bytecode(), moved);
    let late = Err(FormatError::Sequence(SequenceError::MisplacedCommand {
        recorded: 3,
        written: 0,
    }));
    assert_eq!(script(&[(3, Command::End)]).to_bytecode(), late);
    Ok(())
}

#[test]
fn a_command_leads_to_the_start_of_a_command() {
    let refused = |at, target| FormatError::Sequence(SequenceError::UnknownTarget { at, target });
    for command in [
        Command::Jump(5),
        Command::Call(1),
        Command::Jump(0x00FF_FFFF),
    ] {
        let (Command::Jump(target) | Command::Call(target)) = command else {
            unreachable!("the commands above have a target");
        };
        let song = script(&[(0, command), (4, Command::End)]);
        assert_eq!(song.to_bytecode(), Err(refused(0, target)));
    }
    let opened = [0x93, 1, 6, 0, 0, 0xFF, 0x80, 1, 0xFF];
    assert!(Script::read(&opened).is_ok());
    let inside = [0x93, 1, 7, 0, 0, 0xFF, 0x80, 1, 0xFF];
    assert_eq!(Script::read(&inside).err(), Some(refused(0, 7)));
}

#[test]
fn a_sequence_does_not_run_into_its_padding() {
    let refused = |commands| FormatError::Sequence(SequenceError::UnendedSequence { commands });
    let silent = Command::Note {
        key: 0,
        velocity: 0,
        length: Argument::Value(0),
    };
    let after_the_end = script(&[(0, Command::End), (1, silent)]);
    assert_eq!(after_the_end.to_bytecode(), Err(refused(2)));
    assert_eq!(script(&[(0, wait(48))]).to_bytecode(), Err(refused(1)));
    assert_eq!(Script::read(&[0x80, 48]).err(), Some(refused(1)));
    assert_eq!(Script::read(&[0xA2, 0xFF]).err(), Some(refused(1)));
    assert_eq!(Script::read(&[]).err(), Some(refused(0)));
    for ending in [&[0xFF][..], &[0xFD], &[0x94, 0, 0, 0]] {
        assert!(Script::read(ending).is_ok(), "{ending:02x?}");
    }
}

#[test]
fn a_reservation_cut_short_and_a_sequence_past_its_addresses_are_refused() {
    for cut in [&[0xFE][..], &[0xFE, 1]] {
        let refused = Err(FormatError::Truncated {
            expected: 3,
            actual: cut.len(),
        });
        assert_eq!(Script::read(cut), refused);
    }
    let mut longest = vec![0xFC; 1 << 24];
    let last = longest.len() - 1;
    longest[last] = 0xFF;
    assert!(Script::read(&longest).is_ok());
    longest.push(0xFF);
    let refused = Err(FormatError::InvalidBlock {
        format: "SSEQ",
        offset: 0,
        size: longest.len(),
    });
    assert_eq!(Script::read(&longest), refused);
}

#[test]
fn a_file_is_written_around_its_commands() -> Result<(), FormatError> {
    let bytecode = [0x80, 48, 0xFF, 0];
    let file = Sseq::new(0x0102, &bytecode).to_bytes()?;
    let expected = [
        &b"SSEQ"[..],
        &[0xFF, 0xFE, 2, 1, 32, 0, 0, 0, 16, 0, 1, 0],
        b"DATA",
        &[16, 0, 0, 0, 28, 0, 0, 0],
        &bytecode,
    ];
    assert_eq!(file, expected.concat());
    assert_eq!(Sseq::parse(&file)?, Sseq::new(0x0102, &bytecode));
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
