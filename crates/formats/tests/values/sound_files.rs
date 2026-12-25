use playdqmj1_formats::FormatError;
use playdqmj1_formats::audio::sbnk::{
    Instrument, InstrumentBank, InstrumentRecord, MAX_INSTRUMENTS, NotePatch, Sbnk,
};
use playdqmj1_formats::audio::sseq::Sseq;
use playdqmj1_formats::audio::swar::{MAX_WAVES, Swar, Swav, WaveEncoding};

use crate::Fault;

pub const VERSION: u16 = 0x0100;

pub const fn patch(kind: u8, wave: u16) -> NotePatch {
    NotePatch {
        kind,
        wave,
        wave_archive: 3,
        base_key: 60,
        attack: 127,
        decay: 126,
        sustain: 125,
        release: 124,
        pan: 64,
    }
}

fn wave(samples: &[u8]) -> Swav<'_> {
    Swav {
        encoding: WaveEncoding::Pcm8,
        loops: true,
        sample_rate: 0x7FDA,
        timer: 0x01FF,
        loop_start: 1,
        non_loop_len: 3,
        samples,
    }
}

pub fn bank(instruments: &[Option<Instrument>]) -> Result<Vec<u8>, FormatError> {
    let version = VERSION;
    InstrumentBank {
        version,
        instruments,
    }
    .to_bytes()
}

fn read_bank(bytes: &[u8]) -> Result<Vec<Option<Instrument>>, FormatError> {
    let read = |record: &Option<InstrumentRecord<'_>>| {
        record
            .as_ref()
            .map(InstrumentRecord::instrument)
            .transpose()
    };
    Sbnk::parse(bytes)?.instruments().iter().map(read).collect()
}

#[test]
fn a_bank_has_a_table_of_places_then_its_instruments() -> Result<(), Fault> {
    let instruments = [
        None,
        Some(Instrument::Single(patch(2, 7))),
        Some(Instrument::DrumSet {
            low_key: 35,
            high_key: 36,
            patches: vec![patch(1, 1), patch(3, 0)],
        }),
        Some(Instrument::KeySplit {
            regions: [59, 127, 0, 0, 0, 0, 0, 0],
            patches: vec![patch(1, 2), patch(1, 3)],
        }),
    ];
    let mut expected = b"SBNK\xFF\xFE\x00\x01\x90\0\0\0\x10\0\x01\0DATA\x80\0\0\0".to_vec();
    expected.extend([0; 32]);
    expected.extend([4, 0, 0, 0]);
    expected.extend([0, 0, 0, 0]);
    expected.extend([2, 76, 0, 0]);
    expected.extend([16, 86, 0, 0]);
    expected.extend([17, 112, 0, 0]);
    expected.extend([7, 0, 3, 0, 60, 127, 126, 125, 124, 64]);
    expected.extend([35, 36]);
    expected.extend([1, 0, 1, 0, 3, 0, 60, 127, 126, 125, 124, 64]);
    expected.extend([3, 0, 0, 0, 3, 0, 60, 127, 126, 125, 124, 64]);
    expected.extend([59, 127, 0, 0, 0, 0, 0, 0]);
    expected.extend([1, 0, 2, 0, 3, 0, 60, 127, 126, 125, 124, 64]);
    expected.extend([1, 0, 3, 0, 3, 0, 60, 127, 126, 125, 124, 64]);
    let written = bank(&instruments)?;
    assert_eq!(written, expected);
    assert_eq!(read_bank(&written)?, instruments);
    assert_eq!(bank(&instruments[..2])?.len(), 80);
    Ok(())
}

#[test]
fn a_wave_archive_has_a_table_of_places_then_its_waves() -> Result<(), Fault> {
    let samples = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16];
    let archive = Swar::new(VERSION, vec![wave(&samples), wave(&samples)]);
    let mut expected = b"SWAR\xFF\xFE\x00\x01\x7C\0\0\0\x10\0\x01\0DATA\x6C\0\0\0".to_vec();
    expected.extend([0; 32]);
    expected.extend([2, 0, 0, 0, 68, 0, 0, 0, 96, 0, 0, 0]);
    for _ in 0..2 {
        expected.extend([0, 1, 0xDA, 0x7F, 0xFF, 0x01, 1, 0, 3, 0, 0, 0]);
        expected.extend(samples);
    }
    let written = archive.to_bytes()?;
    assert_eq!(written, expected);
    assert_eq!(archive.encoded_len()?, 0x7C);
    assert_eq!(Swar::parse(&written)?, archive);

    let mut empty = b"SWAR\xFF\xFE\x00\x01\x3C\0\0\0\x10\0\x01\0DATA\x2C\0\0\0".to_vec();
    empty.resize(60, 0);
    assert_eq!(Swar::new(VERSION, Vec::new()).to_bytes()?, empty);
    Ok(())
}

#[test]
fn an_instrument_without_its_notes_is_refused() {
    let kind = |kind| FormatError::UnknownRecord {
        table: "SBNK",
        kind,
    };
    let count = |table, declared, actual| FormatError::InvalidRecordCount {
        table,
        declared,
        actual,
    };
    let region = |offset| FormatError::InvalidBlock {
        format: "SBNK_KEY_SPLIT",
        offset,
        size: 8,
    };
    let drums = |low_key, high_key, count| Instrument::DrumSet {
        low_key,
        high_key,
        patches: vec![patch(1, 0); count],
    };
    let split = |regions, count| Instrument::KeySplit {
        regions,
        patches: vec![patch(1, 0); count],
    };
    let backwards = FormatError::InvalidField {
        table: "SBNK_DRUM_SET",
        record: 1,
        field: "low_key",
        value: 41,
        max: 40,
    };
    let mut strange = drums(1, 2, 1);
    if let Instrument::DrumSet { patches, .. } = &mut strange {
        patches.push(patch(16, 0));
    }
    for (instrument, refusal) in [
        (Instrument::Single(patch(0, 0)), kind(0)),
        (Instrument::Single(patch(4, 0)), kind(4)),
        (Instrument::Single(patch(6, 0)), kind(6)),
        (Instrument::Single(patch(16, 0)), kind(16)),
        (strange, kind(16)),
        (drums(41, 40, 0), backwards),
        (drums(40, 41, 1), count("SBNK_DRUM_SET", 2, 1)),
        (drums(40, 41, 3), count("SBNK_DRUM_SET", 2, 3)),
        (
            split([59, 127, 0, 0, 0, 0, 0, 0], 1),
            count("SBNK_KEY_SPLIT", 2, 1),
        ),
        (
            split([59, 127, 0, 0, 0, 0, 0, 0], 3),
            count("SBNK_KEY_SPLIT", 2, 3),
        ),
        (split([0; 8], 0), region(0)),
        (split([59, 0, 127, 0, 0, 0, 0, 0], 1), region(2)),
        (split([59, 40, 127, 0, 0, 0, 0, 0], 3), region(1)),
        (split([59, 60, 60, 0, 0, 0, 0, 0], 3), region(2)),
    ] {
        assert_eq!(bank(&[None, Some(instrument)]), Err(refusal));
    }
}

#[test]
fn a_bank_past_its_addresses_is_refused() -> Result<(), Fault> {
    let too_many = Err(FormatError::TooManyRecords {
        table: "SBNK",
        count: MAX_INSTRUMENTS + 1,
        max: MAX_INSTRUMENTS,
    });
    assert_eq!(bank(&vec![None; MAX_INSTRUMENTS + 1]), too_many);
    assert_eq!(
        read_bank(&bank(&vec![None; MAX_INSTRUMENTS])?)?.len(),
        4_096
    );

    let drums = Some(Instrument::DrumSet {
        low_key: 0,
        high_key: u8::MAX,
        patches: vec![patch(1, 0); 256],
    });
    let single = Some(Instrument::Single(patch(1, 0)));
    let fill = |singles: usize| {
        let mut instruments = vec![drums.clone(); 19];
        instruments.extend(vec![single.clone(); singles]);
        instruments
    };
    let written = bank(&fill(500))?;
    assert_eq!(read_bank(&written)?, fill(500));
    let past = Err(FormatError::InvalidField {
        table: "SBNK",
        record: 518,
        field: "offset",
        value: 65_536,
        max: 65_535,
    });
    assert_eq!(bank(&fill(501)).map(|bytes| bytes.len()), past);
    Ok(())
}

#[test]
fn a_sample_names_one_of_the_four_archives_of_its_bank() {
    let from = |kind, wave_archive| NotePatch {
        wave_archive,
        ..patch(kind, 0)
    };
    let refused = |value| {
        Err(FormatError::InvalidField {
            table: "SBNK",
            record: 0,
            field: "wave_archive",
            value,
            max: 3,
        })
    };
    for (archive, value) in [(4, 4), (u16::MAX, 65_535)] {
        let single = Instrument::Single(from(1, archive));
        let drums = Instrument::DrumSet {
            low_key: 40,
            high_key: 41,
            patches: vec![patch(1, 0), from(1, archive)],
        };
        let split = Instrument::KeySplit {
            regions: [127, 0, 0, 0, 0, 0, 0, 0],
            patches: vec![from(1, archive)],
        };
        for instrument in [single, drums, split] {
            assert_eq!(bank(&[Some(instrument)]), refused(value));
        }
    }
    for patch in [from(1, 0), from(1, 3), from(2, 4), from(3, 4), from(5, 4)] {
        let instrument = Some(Instrument::Single(patch));
        assert!(bank(&[instrument]).is_ok(), "{patch:?}");
    }
}

#[test]
fn a_wave_that_the_console_cannot_play_is_refused() {
    let samples = [0; 20];
    let archive = |wave| Swar::new(VERSION, vec![wave]).to_bytes();
    let good = wave(&samples[..16]);
    let with = |encoding| Swav { encoding, ..good };
    let long = |loop_start, non_loop_len, samples| Swav {
        loop_start,
        non_loop_len,
        samples,
        ..good
    };
    let adpcm = |loop_start, non_loop_len| Swav {
        encoding: WaveEncoding::ImaAdpcm,
        ..long(loop_start, non_loop_len, &samples[..16])
    };
    let unknown = |kind| FormatError::UnknownRecord {
        table: "SWAV",
        kind,
    };
    let length = |expected| FormatError::InvalidLength {
        table: "SWAV",
        expected,
        actual: 16,
    };
    let short = |actual| FormatError::Truncated {
        expected: 16,
        actual,
    };
    let no_loop = |offset| FormatError::InvalidBlock {
        format: "SWAV_loop",
        offset,
        size: 16,
    };
    let alignment = FormatError::InvalidAlignment {
        table: "SWAV",
        size: 19,
        stride: 4,
    };
    let step = Swav {
        samples: &[0, 0, 89, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        ..with(WaveEncoding::ImaAdpcm)
    };
    let bad_step = FormatError::InvalidBlock {
        format: "SWAV_adpcm",
        offset: 2,
        size: 89,
    };
    for (wave, refusal) in [
        (with(WaveEncoding::Unknown(3)), unknown(3)),
        (with(WaveEncoding::Unknown(0)), unknown(0)),
        (long(1, 4, &samples[..19]), alignment),
        (long(1, 2, &samples[..12]), short(12)),
        (long(0, 0, &[]), short(0)),
        (long(1, 2, &samples[..16]), length(12)),
        (long(1, 4, &samples[..16]), length(20)),
        (long(5, 0, &samples[..16]), length(20)),
        (long(4, 0, &samples[..16]), no_loop(16)),
        (adpcm(0, 4), no_loop(0)),
        (step, bad_step),
    ] {
        assert_eq!(archive(wave), Err(refusal), "{wave:?}");
    }
    let once = |wave| Swav {
        loops: false,
        ..wave
    };
    for wave in [
        long(0, 4, &samples[..16]),
        long(3, 1, &samples[..16]),
        long(0, 5, &samples),
        adpcm(1, 3),
        once(adpcm(0, 4)),
        once(long(4, 0, &samples[..16])),
    ] {
        assert!(archive(wave).is_ok(), "{wave:?}");
    }
}

pub fn past_the_card(table: &'static str, value: usize) -> FormatError {
    FormatError::InvalidField {
        table,
        record: 0,
        field: "size",
        value,
        max: 0x2000_0000,
    }
}

#[test]
fn a_file_is_as_large_as_a_card_at_most() {
    let card = 0x2000_0000;
    let bytes = vec![0; card];
    let sequence = |len: usize| Sseq::new(VERSION, &bytes[..len]);
    assert_eq!(sequence(card - 28).encoded_len(), Ok(card));
    let past = Err(past_the_card("SSEQ", card + 1));
    assert_eq!(sequence(card - 27).encoded_len(), past);
    assert_eq!(sequence(card - 27).to_bytes().map(|out| out.len()), past);

    let archive = |lens: &[usize]| {
        let waves = lens.iter().map(|&len| wave(&bytes[..len])).collect();
        Swar::new(VERSION, waves)
    };
    let room = card - 60 - 2 * 16;
    assert_eq!(archive(&[room - 64, 64]).encoded_len(), Ok(card));
    let past = Err(past_the_card("SWAR", card + 4));
    assert_eq!(archive(&[room - 60, 64]).encoded_len(), past);
}

#[test]
fn a_file_past_a_card_is_refused_before_its_memory_is_reserved() {
    let bytes = vec![0; 0x2000_0000];
    let many = |samples, count| Swar::new(VERSION, vec![wave(samples); count]).to_bytes();
    let size = |out: Result<Vec<u8>, FormatError>| out.map(|out| out.len());
    let too_many = Err(FormatError::TooManyRecords {
        table: "SWAR",
        count: MAX_WAVES + 1,
        max: MAX_WAVES,
    });
    assert_eq!(size(many(&bytes[..16], MAX_WAVES + 1)), too_many);
    let whole = MAX_WAVES.saturating_mul(4 + 12 + bytes.len());
    let whole = whole.saturating_add(60);
    let past = Err(past_the_card("SWAR", whole));
    assert_eq!(size(many(&bytes, MAX_WAVES)), past);
}

struct Draw(u64);

impl Draw {
    fn below(&mut self, end: u64) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mixed = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        let mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        (mixed ^ (mixed >> 31)) % end
    }

    fn byte(&mut self) -> u8 {
        let edges = [0, 1, 127, 128, 255];
        match self.below(8) {
            0 => edges[usize::from(self.below(5) == 0)],
            1 => edges[2 + usize::from(self.below(2) == 0) * 2],
            _ => self.below(256).to_le_bytes()[0],
        }
    }

    fn half(&mut self) -> u16 {
        u16::from_le_bytes([self.byte(), self.byte()])
    }

    fn patch(&mut self, kinds: &[u8]) -> NotePatch {
        let kind = kinds[usize::from(self.byte()) % kinds.len()];
        let wave_archive = self.half();
        NotePatch {
            kind,
            wave: self.half(),
            wave_archive: if kind == 1 {
                wave_archive % 4
            } else {
                wave_archive
            },
            base_key: self.byte(),
            attack: self.byte(),
            decay: self.byte(),
            sustain: self.byte(),
            release: self.byte(),
            pan: self.byte(),
        }
    }

    fn instrument(&mut self) -> Option<Instrument> {
        match self.below(4) {
            0 => None,
            1 => Some(Instrument::Single(self.patch(&[1, 2, 3, 5]))),
            2 => {
                let (one, other) = (self.byte(), self.byte());
                let (low_key, high_key) = (one.min(other), one.max(other));
                let patches = (low_key..=high_key)
                    .map(|_| self.patch(&[0, 1, 2, 3, 5]))
                    .collect();
                Some(Instrument::DrumSet {
                    low_key,
                    high_key,
                    patches,
                })
            }
            _ => {
                let mut bounds: Vec<u8> = (0..=self.below(8)).map(|_| self.byte().max(1)).collect();
                bounds.sort_unstable();
                bounds.dedup();
                let mut regions = [0; 8];
                regions[..bounds.len()].copy_from_slice(&bounds);
                let patches = bounds
                    .iter()
                    .map(|_| self.patch(&[0, 1, 2, 3, 5]))
                    .collect();
                Some(Instrument::KeySplit { regions, patches })
            }
        }
    }
}

#[test]
fn a_written_bank_is_read_with_the_same_instruments() -> Result<(), Fault> {
    let mut draw = Draw(1);
    for count in 0..300 {
        let instruments: Vec<_> = (0..count % 21).map(|_| draw.instrument()).collect();
        let version = draw.half();
        let written = InstrumentBank {
            version,
            instruments: &instruments,
        }
        .to_bytes()?;
        assert_eq!(Sbnk::parse(&written)?.version, version);
        assert_eq!(read_bank(&written)?, instruments);
    }
    Ok(())
}

#[test]
fn a_written_wave_archive_is_read_with_the_same_waves() -> Result<(), Fault> {
    let mut draw = Draw(2);
    for count in 0..300 {
        let samples: Vec<Vec<u8>> = (0..count % 9)
            .map(|_| {
                let mut samples = vec![0; 16];
                samples.extend((0..draw.below(9) * 4).map(|_| draw.byte()));
                samples
            })
            .collect();
        let waves = samples.iter().map(|samples| {
            let words = samples.len() as u64 / 4;
            let start = 1 + draw.below(words - 1);
            let kinds = [
                WaveEncoding::Pcm8,
                WaveEncoding::Pcm16,
                WaveEncoding::ImaAdpcm,
            ];
            Swav {
                encoding: kinds[usize::from(draw.byte()) % 3],
                loops: draw.below(2) == 0,
                sample_rate: draw.half(),
                timer: draw.half(),
                loop_start: u16::from_le_bytes([start.to_le_bytes()[0], 0]),
                non_loop_len: u32::from((words - start).to_le_bytes()[0]),
                samples,
            }
        });
        let archive = Swar::new(count, waves.collect());
        assert_eq!(Swar::parse(&archive.to_bytes()?)?, archive);
    }
    Ok(())
}
