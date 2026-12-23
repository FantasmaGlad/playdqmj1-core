use playdqmj1_formats::audio::swar::{Swar, WaveEncoding};
use playdqmj1_formats::audio::wave::decode_wave;
use playdqmj1_formats::audio::{BankInfo, Sdat, SeqInfo, StrmInfo, WaveArcInfo};

use crate::Fault;
use crate::blocks::word;

const LIST_COUNT: usize = 8;
const INFO_RECORDS: usize = 8 + LIST_COUNT * 4;

fn wave(encoding: u8, loop_start: u16, samples: &[u8]) -> Vec<u8> {
    let mut out = vec![encoding, 1];
    out.extend(32_730u16.to_le_bytes());
    out.extend(511u16.to_le_bytes());
    out.extend(loop_start.to_le_bytes());
    out.extend(6u32.to_le_bytes());
    out.extend(samples);
    out
}

fn wave_archive(waves: &[Vec<u8>]) -> Result<Vec<u8>, Fault> {
    let mut start = 60 + waves.len() * 4;
    let mut out = b"SWAR\xFF\xFE\0\x01".to_vec();
    out.extend(word(start + waves.concat().len())?);
    out.extend([16, 0, 1, 0]);
    out.extend(b"DATA");
    out.resize(56, 0);
    out.extend(word(waves.len())?);
    for wave in waves {
        out.extend(word(start)?);
        start += wave.len();
    }
    out.extend(waves.concat());
    Ok(out)
}

#[test]
fn a_loop_starts_at_the_sample_its_encoding_counts() -> Result<(), Fault> {
    let archive = wave_archive(&[
        wave(0, 2, &[0, 1, 2, 3, 4, 5, 6, 7, 0x80, 9, 10, 11]),
        wave(1, 3, &[0, 0, 1, 0, 2, 0, 3, 0, 4, 0, 5, 0, 6, 0x80, 7, 0]),
        wave(2, 2, &[0, 0, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8]),
    ])?;
    let archive = Swar::parse(&archive)?;
    let read: Vec<_> = archive
        .waves()
        .iter()
        .map(|wave| {
            (
                wave.encoding,
                wave.loops,
                wave.sample_rate,
                wave.timer,
                wave.loop_start,
            )
        })
        .collect();
    assert_eq!(
        read,
        [
            (WaveEncoding::Pcm8, true, 32_730, 511, 2),
            (WaveEncoding::Pcm16, true, 32_730, 511, 3),
            (WaveEncoding::ImaAdpcm, true, 32_730, 511, 2),
        ]
    );
    let first_looped = [(8, i16::MIN), (6, -32_762), (8, 27)];
    for (wave, (loop_start, sample)) in archive.waves().iter().zip(first_looped) {
        let decoded = decode_wave(wave)?;
        assert_eq!(decoded.loop_start, loop_start, "{:?}", wave.encoding);
        assert_eq!(decoded.samples[loop_start], sample, "{:?}", wave.encoding);
    }
    Ok(())
}

fn sound_archive(lists: [&[u8]; LIST_COUNT]) -> Result<Vec<u8>, Fault> {
    let mut info = b"INFO".to_vec();
    info.resize(INFO_RECORDS, 0);
    for (index, record) in lists.into_iter().enumerate() {
        if record.is_empty() {
            continue;
        }
        let list = info.len();
        info[8 + index * 4..][..4].copy_from_slice(&word(list)?);
        info.extend(word(2)?);
        info.extend(word(0)?);
        info.extend(word(list + 12)?);
        info.extend(record);
    }
    let info_len = word(info.len())?;
    info[4..8].copy_from_slice(&info_len);
    let fat = b"FAT \x0C\0\0\0\0\0\0\0";
    let mut out = b"SDAT\xFF\xFE\0\x01".to_vec();
    out.resize(0x18, 0);
    out.extend(word(0x40)?);
    out.extend(info_len);
    out.extend(word(0x40 + info.len())?);
    out.extend(word(fat.len())?);
    out.resize(0x40, 0);
    out.extend(info);
    out.extend(fat);
    Ok(out)
}

#[test]
fn sound_records_keep_each_field_in_its_place() -> Result<(), Fault> {
    let archive = sound_archive([
        &[1, 2, 0xAA, 0xBB, 3, 4, 100, 64, 65, 7],
        &[],
        &[5, 6, 0xAA, 0xBB, 1, 0, 2, 0, 3, 0, 0xFF, 0xFF],
        &[9, 1, 0xAA, 0xBB],
        &[],
        &[],
        &[],
        &[7, 8, 0xAA, 0xBB, 90, 50, 3],
    ])?;
    let archive = Sdat::parse(&archive)?;
    let sequence = SeqInfo {
        file_id: 0x0201,
        bank_id: 0x0403,
        volume: 100,
        channel_priority: 64,
        player_priority: 65,
        player_id: 7,
    };
    assert_eq!(archive.sequences(), [None, Some(sequence)]);
    let bank = BankInfo {
        file_id: 0x0605,
        wave_archives: [1, 2, 3, u16::MAX],
    };
    assert_eq!(archive.banks(), [None, Some(bank)]);
    let waves = WaveArcInfo { file_id: 0x0109 };
    assert_eq!(archive.wave_archives(), [None, Some(waves)]);
    let stream = StrmInfo {
        file_id: 0x0807,
        volume: 90,
        priority: 50,
        player_id: 3,
    };
    assert_eq!(archive.streams(), [None, Some(stream)]);
    Ok(())
}
