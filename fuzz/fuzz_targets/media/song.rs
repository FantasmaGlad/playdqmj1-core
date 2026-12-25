use super::container::{Damage, Seeds};
use playdqmj1_core::formats::audio::sbnk::InstrumentBank;
use playdqmj1_core::formats::audio::sseq::Sseq;
use playdqmj1_core::formats::audio::swar::Swar;
use playdqmj1_core::formats::audio::{NamedFile, PlayerInfo, Sdat, SeqInfo, SongArchive};

fn name(seeds: &mut Seeds<'_>) -> Option<String> {
    let len = usize::from(seeds.byte() % 8);
    let letters = seeds.take(len);
    (len != 7).then(|| letters.into_iter().map(char::from).collect())
}

fn is_accepted(name: &str) -> bool {
    !name.is_empty() && name.chars().all(|letter| (' '..='~').contains(&letter))
}

fn check(song: &SongArchive<'_>, bytes: &[u8]) {
    let Ok(read) = Sdat::parse(bytes) else {
        panic!("a song that was written is not read: {song:?}");
    };
    let info = SeqInfo {
        file_id: 0,
        bank_id: 0,
        ..song.info
    };
    assert_eq!(read.sequences(), [Some(info)]);
    let Ok(players) = read.players() else {
        panic!("the player of a written song is not read: {song:?}");
    };
    assert_eq!(players.len(), usize::from(info.player_id) + 1);
    assert_eq!(players.last(), Some(&Some(song.player)));
    for symbol in read.sequence_symbols() {
        assert_eq!(symbol.as_deref(), song.sequence.name);
    }
    assert_eq!(read.file_data(0), Ok(song.sequence.data));
    assert_eq!(read.file_data(1), Ok(song.bank.data));
    let [Some(bank)] = read.banks() else {
        panic!("a written song has one bank: {read:?}");
    };
    for (id, file) in bank.wave_archives.iter().zip(&song.wave_archives) {
        let archive = read.wave_archives().get(usize::from(*id)).copied();
        let data = archive.flatten().map(|a| read.file_data(a.file_id));
        assert_eq!(data, file.map(|file| Ok(file.data)));
    }
}

pub fn fuzz(damage: Damage<'_>, mut seeds: Seeds<'_>) {
    let bytecode = seeds.take(4);
    let sequence = Sseq::new(0x0100, &bytecode).to_bytes().unwrap_or_default();
    let bank = InstrumentBank {
        version: 0x0100,
        instruments: &[],
    };
    let bank = bank.to_bytes().unwrap_or_default();
    let waves = [1, 2, 3, 4].map(|version| Swar::new(version, Vec::new()).to_bytes());
    let waves = waves.map(Result::unwrap_or_default);
    let slots = seeds.byte();
    let names = [(); 7].map(|()| name(&mut seeds));
    let archive = |slot: usize| {
        (slots >> slot & 1 == 1).then_some(NamedFile {
            name: names[slot].as_deref(),
            data: &waves[slot],
        })
    };
    let song = SongArchive {
        sequence: NamedFile {
            name: names[4].as_deref(),
            data: &sequence,
        },
        info: SeqInfo {
            file_id: u16::from(seeds.byte()),
            bank_id: u16::from(seeds.byte()),
            volume: seeds.byte(),
            channel_priority: seeds.byte(),
            player_priority: seeds.byte(),
            player_id: seeds.byte() % 34,
        },
        bank: NamedFile {
            name: names[5].as_deref(),
            data: &bank,
        },
        wave_archives: [0, 1, 2, 3].map(archive),
        player: PlayerInfo {
            sequences: u16::from(seeds.byte()),
            voices: u16::from_le_bytes([seeds.byte(), seeds.byte()]),
            heap: u32::from(seeds.byte()) << 24,
        },
        player_name: names[6].as_deref(),
    };
    let archives = song.wave_archives.iter().flatten().map(|file| file.name);
    let others = [song.sequence.name, song.bank.name, song.player_name];
    let accepted = archives.chain(others).flatten().all(is_accepted) && song.info.player_id < 32;
    let written = song.to_bytes();
    assert_eq!(written.is_ok(), accepted, "{song:?}");
    if let Ok(bytes) = written {
        assert_eq!(song.encoded_len(), Ok(bytes.len()));
        check(&song, &bytes);
        let _ = Sdat::parse(&damage.apply(bytes));
    }
}
