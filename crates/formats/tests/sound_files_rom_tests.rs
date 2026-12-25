mod rom;

use playdqmj1_formats::FormatError;
use playdqmj1_formats::audio::sbnk::{Instrument, InstrumentBank, InstrumentRecord, Sbnk};
use playdqmj1_formats::audio::sseq::{Command, Script, Sseq};
use playdqmj1_formats::audio::swar::Swar;
use playdqmj1_formats::audio::{BankInfo, NamedFile, PlayerInfo, Sdat, SeqInfo, SongArchive};
use playdqmj1_nds::Rom;

type Fault = Box<dyn std::error::Error>;

const MUSIC_PLAYERS: u8 = 2;

fn with_sounds(check: impl Fn(&Sdat<'_>) -> Result<(), Fault>) -> Result<(), Fault> {
    let bytes = rom::read_eur()?;
    let rom = Rom::parse(&bytes)?;
    let file = rom.nitrofs().file_by_path("sound_data.sdat");
    let data = file.ok_or("the ROM has no sound_data.sdat")??;
    check(&Sdat::parse(data)?)
}

fn instruments(bank: &Sbnk<'_>) -> Result<Vec<Option<Instrument>>, FormatError> {
    let records = bank.instruments().iter();
    records
        .map(|record| {
            record
                .as_ref()
                .map(InstrumentRecord::instrument)
                .transpose()
        })
        .collect()
}

#[test]
#[ignore = "requires a EUR ROM in PLAYDQMJ1_ROM_EUR"]
fn the_players_of_the_game_share_the_voices_between_music_and_effects() -> Result<(), Fault> {
    with_sounds(|sounds| {
        let player = |voices| {
            Some(PlayerInfo {
                sequences: 1,
                voices,
                heap: 0,
            })
        };
        let mut expected = vec![player(0x0FFF), player(0x0FFF), player(0xFFFF)];
        expected.resize(32, player(0xF000));
        assert_eq!(sounds.players()?, expected);
        Ok(())
    })
}

#[test]
#[ignore = "requires a EUR ROM in PLAYDQMJ1_ROM_EUR"]
fn the_wave_archives_of_the_game_are_written_with_the_same_bytes() -> Result<(), Fault> {
    with_sounds(|sounds| {
        let mut same = 0;
        for archive in sounds.wave_archives().iter().flatten() {
            let file = sounds.file_data(archive.file_id)?;
            assert_eq!(Swar::parse(file)?.to_bytes()?, file);
            same += 1;
        }
        assert_eq!(same, 31);
        Ok(())
    })
}

#[test]
#[ignore = "requires a EUR ROM in PLAYDQMJ1_ROM_EUR"]
fn the_banks_of_the_game_are_written_with_the_same_instruments() -> Result<(), Fault> {
    with_sounds(|sounds| {
        let (mut banks, mut same) = (0, 0);
        for info in sounds.banks().iter().flatten() {
            let file = sounds.file_data(info.file_id)?;
            let bank = Sbnk::parse(file)?;
            let instruments = instruments(&bank)?;
            let written = InstrumentBank {
                version: bank.version,
                instruments: &instruments,
            }
            .to_bytes()?;
            let read = Sbnk::parse(&written)?;
            assert_eq!(self::instruments(&read)?, instruments);
            assert_eq!((read.version, written.len()), (bank.version, file.len()));
            let in_table_order = bank
                .instruments()
                .iter()
                .flatten()
                .is_sorted_by_key(|r| r.offset);
            assert_eq!(written == file, in_table_order);
            banks += 1;
            same += usize::from(written == file);
        }
        assert_eq!((banks, same), (31, 10));
        Ok(())
    })
}

fn is_music(info: SeqInfo, file: &[u8]) -> Result<bool, FormatError> {
    let script = Script::read(Sseq::parse(file)?.bytecode())?;
    let mut commands = script.instructions.iter().map(|(_, one)| one.command);
    let plays = commands.any(|command| matches!(command, Command::Note { .. }));
    Ok(info.player_id < MUSIC_PLAYERS && plays)
}

fn check_song(sounds: &Sdat<'_>, id: usize, info: SeqInfo) -> Result<(), Fault> {
    let name = sounds.sequence_symbols()[id].as_deref();
    let source = sounds.banks()[usize::from(info.bank_id)].ok_or("the song has no bank")?;
    let sequence = sounds.file_data(info.file_id)?;
    let bank = sounds.file_data(source.file_id)?;
    let mut waves = [None; 4];
    for (slot, &archive) in waves.iter_mut().zip(&source.wave_archives) {
        if archive != u16::MAX {
            let archive = sounds.wave_archives()[usize::from(archive)].ok_or("no waves")?;
            *slot = Some(sounds.file_data(archive.file_id)?);
        }
    }
    let player = sounds.players()?[usize::from(info.player_id)].ok_or("no player")?;
    let file = |data| NamedFile { name: None, data };
    let song = SongArchive {
        sequence: NamedFile {
            name,
            data: sequence,
        },
        info,
        bank: file(bank),
        wave_archives: waves.map(|waves| waves.map(file)),
        player,
        player_name: None,
    };
    let written = song.to_bytes()?;
    assert_eq!(song.encoded_len()?, written.len());
    let read = Sdat::parse(&written)?;
    let own = SeqInfo {
        file_id: 0,
        bank_id: 0,
        ..info
    };
    assert_eq!(read.sequences(), [Some(own)]);
    assert_eq!(read.sequence_symbols(), [name.map(str::to_owned)]);
    assert_eq!(read.players()?.last(), Some(&Some(player)));
    assert_eq!(read.players()?.len(), usize::from(info.player_id) + 1);
    assert_eq!(read.file_data(0)?, sequence);
    assert_eq!(read.file_data(1)?, bank);
    let [Some(BankInfo { wave_archives, .. })] = *read.banks() else {
        return Err("the written archive has no bank".into());
    };
    for (slot, original) in wave_archives.iter().zip(waves) {
        let archive = read.wave_archives().get(usize::from(*slot));
        let archive = archive.copied().flatten();
        let data = archive.map(|a| read.file_data(a.file_id)).transpose()?;
        assert_eq!(data, original);
    }
    Ok(())
}

#[test]
#[ignore = "requires a EUR ROM in PLAYDQMJ1_ROM_EUR"]
fn each_music_of_the_game_is_written_alone_with_its_files() -> Result<(), Fault> {
    with_sounds(|sounds| {
        let mut songs = 0;
        for (id, info) in sounds.sequences().iter().enumerate() {
            let Some(info) = *info else { continue };
            if is_music(info, sounds.file_data(info.file_id)?)? {
                check_song(sounds, id, info)?;
                songs += 1;
            }
        }
        assert_eq!(songs, 24);
        Ok(())
    })
}
