use super::container::{Damage, Seeds, header, len_u16, len_u32, sized_block};
use playdqmj1_core::formats::audio::DATA_MAGIC;
use playdqmj1_core::formats::audio::sbnk::{
    DRUM_SET_KIND, Instrument, KEY_SPLIT_KIND, KEY_SPLIT_REGIONS, SBNK_MAGIC, Sbnk,
};
use playdqmj1_core::formats::audio::sseq::{SSEQ_MAGIC, Sseq};
use playdqmj1_core::formats::audio::swar::{SWAR_MAGIC, Swar};
use playdqmj1_core::formats::audio::wave::{ADPCM_HEADER_LEN, decode_wave};

const TABLE_START: usize = 60;

fn data_file(magic: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let block = sized_block(&DATA_MAGIC, body);
    let mut out = header(magic, 16 + block.len(), 1);
    out.extend(block);
    out
}

fn table_file(magic: &[u8; 4], entries: &[[u8; 4]], items: &[Vec<u8>]) -> Vec<u8> {
    let table = entries.concat();
    let count = len_u32(entries.len());
    data_file(
        magic,
        &[&[0; 32][..], &count, &table, &items.concat()].concat(),
    )
}

pub fn fuzz_sequence(damage: Damage<'_>, mut seeds: Seeds<'_>) {
    let len = usize::from(seeds.byte() % 32);
    let bytecode = seeds.take(len);
    let bytes = data_file(&SSEQ_MAGIC, &[&len_u32(28)[..], &bytecode].concat());
    let parsed = Sseq::parse(&bytes).map(|sequence| sequence.bytecode().to_vec());
    assert_eq!(parsed, Ok(bytecode));
    let _ = Sseq::parse(&damage.apply(bytes));
}

fn instrument(seeds: &mut Seeds<'_>) -> (u8, Vec<u8>, usize) {
    let patches = seeds.count(4);
    match seeds.byte() % 7 {
        0 => {
            let low = seeds.byte() & 0x7F;
            let head = [low, low + patches.to_le_bytes()[0] - 1];
            let body = [&head[..], &seeds.take(patches * 12)].concat();
            (DRUM_SET_KIND, body, patches)
        }
        1 => {
            let mut regions = vec![0; KEY_SPLIT_REGIONS];
            for (region, slot) in regions.iter_mut().take(patches).enumerate() {
                *slot = 1 + region.to_le_bytes()[0] * 30;
            }
            regions.extend(seeds.take(patches * 12));
            (KEY_SPLIT_KIND, regions, patches)
        }
        kind => (kind - 1, seeds.take(10), 1),
    }
}

fn check_instrument(parsed: &Instrument, body: &[u8], patches: usize) {
    let (first_key, found, wave_at) = match parsed {
        Instrument::Single(_) => (0, 1, 0),
        Instrument::DrumSet {
            low_key, patches, ..
        } => (*low_key, patches.len(), 4),
        Instrument::KeySplit { patches, .. } => (0, patches.len(), KEY_SPLIT_REGIONS + 2),
    };
    assert_eq!(found, patches);
    let wave = parsed.resolve(first_key).map(|patch| patch.wave);
    assert_eq!(
        wave,
        Some(u16::from_le_bytes([body[wave_at], body[wave_at + 1]]))
    );
}

pub fn fuzz_bank(damage: Damage<'_>, mut seeds: Seeds<'_>) {
    let built: Vec<_> = (0..seeds.count(4))
        .map(|_| instrument(&mut seeds))
        .collect();
    let mut start = TABLE_START + (built.len() + 1) * 4;
    let mut entries = vec![[0; 4]];
    let mut bodies = Vec::new();
    for (kind, body, _) in &built {
        let [low, high] = len_u16(start);
        entries.push([*kind, low, high, 0]);
        start += body.len();
        bodies.push(body.clone());
    }
    let bytes = table_file(&SBNK_MAGIC, &entries, &bodies);
    match Sbnk::parse(&bytes).as_ref().map(Sbnk::instruments) {
        Ok([None, records @ ..]) => {
            assert_eq!(records.len(), built.len());
            for (record, (_, body, patches)) in records.iter().zip(&built) {
                let parsed = record.and_then(|r| r.instrument().ok());
                assert!(parsed.is_some());
                parsed
                    .iter()
                    .for_each(|p| check_instrument(p, body, *patches));
            }
        }
        other => panic!("a complete bank was misread: {other:?}"),
    }
    if let Ok(bank) = Sbnk::parse(&damage.apply(bytes)) {
        for instrument in bank.instruments().iter().flatten().map(|r| r.instrument()) {
            let _ = instrument.map(|i| i.resolve(seeds.byte()).copied());
        }
    }
}

fn wave(seeds: &mut Seeds<'_>) -> Vec<u8> {
    let encoding = seeds.byte() % 3;
    let len = 4 * seeds.count(8);
    let mut out = vec![encoding, 0];
    out.extend(seeds.take(10));
    let samples = seeds.take(len);
    out.extend_from_slice(&samples);
    out[14] = samples[2] % 89;
    out
}

pub fn fuzz_waves(damage: Damage<'_>, mut seeds: Seeds<'_>) {
    let built: Vec<_> = (0..seeds.count(4)).map(|_| wave(&mut seeds)).collect();
    let mut start = TABLE_START + built.len() * 4;
    let mut entries = Vec::new();
    for item in &built {
        entries.push(len_u32(start));
        start += item.len();
    }
    let bytes = table_file(&SWAR_MAGIC, &entries, &built);
    match Swar::parse(&bytes) {
        Ok(archive) => {
            assert_eq!(archive.waves().len(), built.len());
            for (parsed, written) in archive.waves().iter().zip(&built) {
                assert_eq!(parsed.samples, &written[12..]);
                assert_eq!(parsed.sample_rate.to_le_bytes(), written[2..4]);
                let sample_count = match written[0] {
                    0 => parsed.samples.len(),
                    1 => parsed.samples.len() / 2,
                    _ => (parsed.samples.len() - ADPCM_HEADER_LEN) * 2,
                };
                let decoded = decode_wave(parsed).map(|pcm| pcm.samples.len());
                assert_eq!(decoded, Ok(sample_count));
            }
        }
        Err(err) => panic!("a complete wave archive was refused: {err}"),
    }
    if let Ok(archive) = Swar::parse(&damage.apply(bytes)) {
        for swav in archive.waves() {
            let _ = decode_wave(swav);
        }
    }
}
