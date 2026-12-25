use playdqmj1_formats::FormatError;
use playdqmj1_formats::audio::sbnk::Instrument;
use playdqmj1_formats::audio::sseq::Sseq;
use playdqmj1_formats::audio::swar::Swar;
use playdqmj1_formats::audio::{
    BankInfo, NamedFile, PlayerInfo, Sdat, SeqInfo, SongArchive, WaveArcInfo,
};

use crate::Fault;
use crate::sound_files::{VERSION, bank, past_the_card, patch};

fn words(values: &[u32]) -> Vec<u8> {
    values.iter().flat_map(|word| word.to_le_bytes()).collect()
}

const INFO: SeqInfo = SeqInfo {
    file_id: 0,
    bank_id: 0,
    volume: 100,
    channel_priority: 64,
    player_priority: 65,
    player_id: 1,
};
const PLAYER: PlayerInfo = PlayerInfo {
    sequences: 1,
    voices: 0x0FFF,
    heap: 0x0102_0304,
};

struct Files {
    sequence: Vec<u8>,
    bank: Vec<u8>,
    waves: Vec<u8>,
}

impl Files {
    fn new() -> Result<Self, FormatError> {
        Ok(Self {
            sequence: Sseq::new(VERSION, &[0xFF, 0, 0, 0]).to_bytes()?,
            bank: bank(&[])?,
            waves: Swar::new(VERSION, Vec::new()).to_bytes()?,
        })
    }

    fn song<'a>(&'a self, names: [Option<&'a str>; 4]) -> SongArchive<'a> {
        let [sequence, bank, waves, player_name] = names;
        let file = |name, data| NamedFile { name, data };
        SongArchive {
            sequence: file(sequence, &self.sequence),
            info: SeqInfo {
                file_id: 0xDEAD,
                bank_id: 0xBEEF,
                ..INFO
            },
            bank: file(bank, &self.bank),
            wave_archives: [
                Some(file(waves, &self.waves)),
                None,
                Some(file(None, &self.waves)),
                None,
            ],
            player: PLAYER,
            player_name,
        }
    }
}

fn song_symbols() -> Vec<u8> {
    let mut symbols = b"SYMB".to_vec();
    symbols.extend(words(&[
        0x90, 0x40, 0x48, 0x4C, 0x54, 0x60, 0x6C, 0x70, 0x74,
    ]));
    symbols.extend([0; 24]);
    symbols.extend(words(&[1, 0x78, 0, 1, 0x7C, 2, 0x81, 0]));
    symbols.extend(words(&[2, 0, 0x86, 0, 0, 0]));
    symbols.extend(b"SEQ\0BANK\0WAVE\0PLAYER\0\0\0\0");
    symbols
}

fn song_info() -> Vec<u8> {
    let mut info = b"INFO".to_vec();
    info.extend(words(&[
        0xA0, 0x40, 0x54, 0x58, 0x6C, 0x80, 0x94, 0x98, 0x9C,
    ]));
    info.extend([0; 24]);
    info.extend(words(&[1, 0x48]));
    info.extend([0, 0, 0, 0, 0, 0, 100, 64, 65, 1, 0, 0]);
    info.extend(words(&[0, 1, 0x60]));
    info.extend([1, 0, 0, 0, 0, 0, 0xFF, 0xFF, 1, 0, 0xFF, 0xFF]);
    info.extend(words(&[2, 0x78, 0x7C, 2, 3]));
    info.extend(words(&[2, 0, 0x8C]));
    info.extend([1, 0, 0xFF, 0x0F, 4, 3, 2, 1]);
    info.extend(words(&[0, 0, 0]));
    info
}

fn song_files(first: u32) -> Vec<u8> {
    let mut out = b"FAT ".to_vec();
    out.extend(words(&[0x4C, 4]));
    out.extend(words(&[first, 32, 0, 0]));
    out.extend(words(&[first + 0x20, 60, 0, 0]));
    out.extend(words(&[first + 0x60, 60, 0, 0]));
    out.extend(words(&[first + 0xA0, 60, 0, 0]));
    out.extend(b"FILE");
    out
}

#[test]
fn a_song_archive_has_the_blocks_of_the_console() -> Result<(), Fault> {
    let files = Files::new()?;
    let song = files.song([Some("SEQ"), Some("BANK"), Some("WAVE"), Some("PLAYER")]);
    let mut expected = b"SDAT\xFF\xFE\x00\x01\xC0\x02\0\0\x40\0\x04\0".to_vec();
    expected.extend(words(&[0x40, 0x90, 0xD0, 0xA0, 0x170, 0x4C, 0x1BC, 0x104]));
    expected.extend([0; 16]);
    expected.extend(song_symbols());
    expected.extend(song_info());
    expected.extend(song_files(0x1E0));
    expected.extend(words(&[0x104, 4, 0]));
    for (file, end) in [
        (&files.sequence, 0x200),
        (&files.bank, 0x240),
        (&files.waves, 0x280),
        (&files.waves, 0x2C0),
    ] {
        expected.resize(expected.len().next_multiple_of(0x20), 0);
        expected.extend(file);
        expected.resize(end, 0);
    }
    let written = song.to_bytes()?;
    assert_eq!(written, expected);
    assert_eq!(song.encoded_len()?, 0x2C0);

    let read = Sdat::parse(&written)?;
    let bank = BankInfo {
        file_id: 1,
        wave_archives: [0, u16::MAX, 1, u16::MAX],
    };
    assert_eq!(read.sequences(), [Some(INFO)]);
    assert_eq!(read.banks(), [Some(bank)]);
    let waves = [2, 3].map(|file_id| Some(WaveArcInfo { file_id }));
    assert_eq!(read.wave_archives(), waves);
    assert_eq!(read.players()?, [None, Some(PLAYER)]);
    assert_eq!(read.streams(), []);
    assert_eq!(read.sequence_symbols(), [Some("SEQ".to_owned())]);
    assert_eq!(read.file_data(0)?, files.sequence);
    assert_eq!(read.file_data(1)?, files.bank);
    assert_eq!(read.file_data(2)?, files.waves);
    assert_eq!(read.file_data(3)?, files.waves);
    Ok(())
}

#[test]
fn a_song_archive_without_a_name_has_no_symbol_block() -> Result<(), Fault> {
    let files = Files::new()?;
    let written = files.song([None; 4]).to_bytes()?;
    let mut expected = b"SDAT\xFF\xFE\x00\x01\x20\x02\0\0\x40\0\x03\0".to_vec();
    expected.extend(words(&[0, 0, 0x40, 0xA0, 0xE0, 0x4C, 0x12C, 0xF4]));
    expected.extend([0; 16]);
    expected.extend(song_info());
    expected.extend(song_files(0x140));
    assert_eq!(written[..expected.len()], expected);
    assert_eq!(written.len(), 0x220);
    assert_eq!(files.song([None; 4]).encoded_len()?, 0x220);
    assert_eq!(Sdat::parse(&written)?.sequence_symbols(), []);

    let named = files.song([None, None, None, Some("PLAYER")]).to_bytes()?;
    assert_eq!(Sdat::parse(&named)?.sequence_symbols(), [None]);
    Ok(())
}

#[test]
fn a_name_that_is_not_printable_ascii_is_refused() -> Result<(), Fault> {
    let files = Files::new()?;
    for name in ["", "a\0b", "a\nb", "é", "曲", "\u{7F}"] {
        for place in 0..4 {
            let mut names = [None; 4];
            names[place] = Some(name);
            let refused = Err(FormatError::InvalidName {
                table: "SDAT_SYMB",
                record: usize::from(place == 3),
            });
            assert_eq!(files.song(names).to_bytes(), refused, "{name:?} {place}");
        }
    }
    let printable = files.song([Some(" ~"), None, None, None]).to_bytes()?;
    let names = Sdat::parse(&printable)?.sequence_symbols().to_vec();
    assert_eq!(names, [Some(" ~".to_owned())]);
    Ok(())
}

#[test]
fn a_song_archive_refuses_a_file_that_is_not_the_one_expected() -> Result<(), Fault> {
    let files = Files::new()?;
    let song = files.song([None; 4]);
    let refused = |expected: &[u8; 4], actual: &[u8; 4]| {
        Err(FormatError::InvalidMagic {
            expected: *expected,
            actual: *actual,
        })
    };
    let mut wrong = song;
    wrong.sequence.data = &files.bank;
    assert_eq!(wrong.to_bytes(), refused(b"SSEQ", b"SBNK"));
    let mut wrong = song;
    wrong.bank.data = &files.waves;
    assert_eq!(wrong.to_bytes(), refused(b"SBNK", b"SWAR"));
    let mut wrong = song;
    wrong.wave_archives[2] = Some(song.sequence);
    assert_eq!(wrong.to_bytes(), refused(b"SWAR", b"SSEQ"));
    Ok(())
}

#[test]
fn a_song_archive_copies_a_file_that_the_console_reads() -> Result<(), Fault> {
    let files = Files::new()?;
    let mut mute = bank(&[Some(Instrument::Single(patch(1, 0)))])?;
    mute[60] = 9;
    let mut song = files.song([None; 4]);
    song.bank.data = &mute;
    song.wave_archives = [None; 4];
    let written = song.to_bytes()?;
    assert_eq!(Sdat::parse(&written)?.file_data(1)?, mute);
    Ok(())
}

#[test]
fn a_song_plays_on_one_of_the_players_of_the_game() -> Result<(), Fault> {
    let files = Files::new()?;
    let on = |player_id| {
        let mut song = files.song([None; 4]);
        song.info.player_id = player_id;
        song.to_bytes()
    };
    assert_eq!(Sdat::parse(&on(31)?)?.players()?.len(), 32);
    for player in [32, u8::MAX] {
        let refused = Err(FormatError::InvalidField {
            table: "SDAT_INFO",
            record: 0,
            field: "player_id",
            value: usize::from(player),
            max: 31,
        });
        assert_eq!(on(player), refused);
    }
    Ok(())
}

#[test]
fn an_archive_with_a_false_player_keeps_its_sounds() -> Result<(), Fault> {
    let files = Files::new()?;
    let good = files.song([Some("SEQ"), None, None, None]).to_bytes()?;
    let info = good.windows(4).position(|name| name == b"INFO");
    let info = info.ok_or("the archive has no records")?;
    let list = info + 0x80;
    assert_eq!(good[list..list + 12], words(&[2, 0, 0x8C]));
    let mut record = good.clone();
    record[list + 8..list + 12].copy_from_slice(&[0, 0, 0xFF, 0xFF]);
    let mut count = good.clone();
    count[list..list + 4].copy_from_slice(&[0xFF; 4]);
    let good = Sdat::parse(&good)?;
    for bytes in [record, count] {
        let read = Sdat::parse(&bytes)?;
        assert!(read.players().is_err());
        assert_eq!(read.sequences(), good.sequences());
        assert_eq!(read.banks(), good.banks());
        assert_eq!(read.wave_archives(), good.wave_archives());
        assert_eq!(read.streams(), good.streams());
        assert_eq!(read.sequence_symbols(), good.sequence_symbols());
        assert_eq!(read.fat(), good.fat());
    }
    Ok(())
}

#[test]
fn a_song_archive_is_as_large_as_a_card_at_most() -> Result<(), Fault> {
    let card = 0x2000_0000;
    let files = Files::new()?;
    let mut waves = vec![0; card];
    waves[..files.waves.len()].copy_from_slice(&files.waves);
    let with = |len: usize| {
        let mut song = files.song([None; 4]);
        song.wave_archives[2] = song.wave_archives[0];
        if let Some(archive) = &mut song.wave_archives[2] {
            archive.data = &waves[..len];
        }
        song
    };
    let before = 0x1E0;
    assert_eq!(with(card - before).encoded_len(), Ok(card));
    let past = Err(past_the_card("SDAT", card + 32));
    assert_eq!(with(card - before + 1).encoded_len(), past);
    assert_eq!(
        with(card - before + 1).to_bytes().map(|out| out.len()),
        past
    );
    Ok(())
}

#[test]
fn the_names_of_a_song_count_in_its_size() -> Result<(), Fault> {
    let files = Files::new()?;
    let name = String::from_utf8(vec![0; 0x0800_0000])?;
    let long = files.song([Some(&name); 4]);
    let past = Err(past_the_card("SDAT_SYMB", 0x2000_0000 + 0x40 + 0x78 + 4));
    assert_eq!(long.encoded_len(), past);
    assert_eq!(long.to_bytes().map(|out| out.len()), past);
    Ok(())
}
