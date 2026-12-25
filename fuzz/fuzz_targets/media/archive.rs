use super::container::{Damage, Seeds, header, len_u32, put, sized_block};
use playdqmj1_core::formats::FormatError;
use playdqmj1_core::formats::audio::{
    BankInfo, FAT_MAGIC, INFO_MAGIC, PlayerInfo, SDAT_HEADER_LEN, SDAT_MAGIC, SYMB_MAGIC, Sdat,
    SdatIndex, SeqInfo, StrmInfo, WaveArcInfo,
};

const LIST_POINTERS: [usize; 5] = [8, 16, 20, 24, 36];
const RECORD_LEN: usize = 12;

struct Archive {
    symbols: Vec<Option<String>>,
    symb: Vec<u8>,
    lists: [Vec<Option<Vec<u8>>>; 5],
    files: Vec<Vec<u8>>,
}

fn build_symbols(seeds: &mut Seeds<'_>) -> (Vec<Option<String>>, Vec<u8>) {
    let letter = char::from(b'A' + seeds.byte() % 26);
    let pool = letter.to_string().repeat(usize::from(seeds.byte() % 64));
    let count = usize::from(seeds.byte() % 16);
    let names_start = 16 + count * 4;
    let mut offsets = Vec::new();
    let symbols = (0..count)
        .map(|_| {
            let pick = usize::from(seeds.byte());
            let start = pick % (pool.len() + 1);
            let named = pick != 0;
            offsets.push(len_u32(usize::from(named) * (names_start + start)));
            named.then(|| pool[start..].to_owned())
        })
        .collect();
    let body = [
        &len_u32(12)[..],
        &len_u32(count),
        &offsets.concat(),
        pool.as_bytes(),
        &[0],
    ];
    (symbols, sized_block(&SYMB_MAGIC, &body.concat()))
}

impl Archive {
    fn build(seeds: &mut Seeds<'_>) -> Self {
        let (symbols, symb) = build_symbols(seeds);
        let lists = [(); 5].map(|()| {
            (0..seeds.byte() % 4)
                .map(|_| (seeds.byte() & 7 != 0).then(|| seeds.take(RECORD_LEN)))
                .collect()
        });
        let files = (0..seeds.byte() % 4)
            .map(|_| {
                let len = usize::from(seeds.byte() % 16);
                seeds.take(len)
            })
            .collect();
        Self {
            symbols,
            symb,
            lists,
            files,
        }
    }

    fn info(&self) -> Vec<u8> {
        let mut out = vec![0; 40];
        put(&mut out, 0, &INFO_MAGIC);
        for (pointer, list) in LIST_POINTERS.into_iter().zip(&self.lists) {
            let start = out.len();
            put(&mut out, pointer, &len_u32(start));
            out.extend_from_slice(&len_u32(list.len()));
            let mut record_start = start + 4 + list.len() * 4;
            for record in list {
                out.extend_from_slice(&len_u32(record.as_ref().map_or(0, |_| record_start)));
                record_start += record.as_ref().map_or(0, Vec::len);
            }
            out.extend(list.iter().flatten().flatten());
        }
        out
    }

    fn encode(&self) -> (Vec<u8>, usize) {
        let info = self.info();
        let fat_len = 12 + self.files.len() * 16;
        let head_len = SDAT_HEADER_LEN + self.symb.len() + info.len() + fat_len;
        let mut fat = [FAT_MAGIC, len_u32(fat_len), len_u32(self.files.len())].concat();
        let mut start = head_len;
        for file in &self.files {
            fat.extend([len_u32(start), len_u32(file.len()), [0; 4], [0; 4]].concat());
            start += file.len();
        }
        let mut out = header(&SDAT_MAGIC, start, 3);
        let mut start = SDAT_HEADER_LEN;
        for block in [&self.symb, &info, &fat] {
            out.extend([len_u32(start), len_u32(block.len())].concat());
            start += block.len();
        }
        out.resize(SDAT_HEADER_LEN, 0);
        out.extend([&self.symb[..], &info, &fat, &self.files.concat()].concat());
        (out, head_len)
    }

    fn check(&self, sdat: &Sdat<'_>) {
        assert_eq!(sdat.sequence_symbols(), self.symbols);
        for (file_id, file) in (0..).zip(&self.files) {
            assert_eq!(sdat.file_data(file_id), Ok(&file[..]));
        }
        assert_eq!(sdat.fat().len(), self.files.len());
        let [sequences, banks, waves, players, streams] = &self.lists;
        assert_eq!(sdat.sequences(), decode(sequences, sequence));
        assert_eq!(sdat.banks(), decode(banks, bank));
        assert_eq!(sdat.wave_archives(), decode(waves, wave_archive));
        assert_eq!(sdat.players(), Ok(&decode(players, player)[..]));
        assert_eq!(sdat.streams(), decode(streams, stream));
    }
}

fn decode<T>(list: &[Option<Vec<u8>>], read: impl Fn(&[u8]) -> T) -> Vec<Option<T>> {
    list.iter().map(|r| r.as_deref().map(&read)).collect()
}

fn half(record: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([record[at], record[at + 1]])
}

fn sequence(r: &[u8]) -> SeqInfo {
    SeqInfo {
        file_id: half(r, 0),
        bank_id: half(r, 4),
        volume: r[6],
        channel_priority: r[7],
        player_priority: r[8],
        player_id: r[9],
    }
}

fn bank(r: &[u8]) -> BankInfo {
    BankInfo {
        file_id: half(r, 0),
        wave_archives: [half(r, 4), half(r, 6), half(r, 8), half(r, 10)],
    }
}

fn wave_archive(r: &[u8]) -> WaveArcInfo {
    WaveArcInfo {
        file_id: half(r, 0),
    }
}

fn player(r: &[u8]) -> PlayerInfo {
    PlayerInfo {
        sequences: half(r, 0),
        voices: half(r, 2),
        heap: u32::from_le_bytes([r[4], r[5], r[6], r[7]]),
    }
}

fn stream(r: &[u8]) -> StrmInfo {
    StrmInfo {
        file_id: half(r, 0),
        volume: r[4],
        priority: r[5],
        player_id: r[6],
    }
}

pub fn fuzz(damage: Damage<'_>, mut seeds: Seeds<'_>) {
    let built = Archive::build(&mut seeds);
    let (bytes, head_len) = built.encode();
    let name_bytes: usize = built.symbols.iter().flatten().map(String::len).sum();
    match Sdat::parse(&bytes) {
        Ok(sdat) => {
            assert!(name_bytes <= built.symb.len());
            built.check(&sdat);
            assert_eq!(SdatIndex::head_len(&bytes), Ok(head_len));
            let index = SdatIndex::parse(&bytes[..head_len], bytes.len());
            assert_eq!(index.as_ref(), Ok(sdat.index()));
        }
        Err(FormatError::TooManyRecords { max, .. }) => {
            assert_eq!(max, built.symb.len());
            assert!(name_bytes > max);
        }
        Err(err) => panic!("a complete archive was refused: {err}"),
    }
    let damaged = damage.apply(bytes);
    if let Ok(sdat) = Sdat::parse(&damaged) {
        for file_id in 0..=u16::try_from(sdat.fat().len()).unwrap_or(u16::MAX) {
            let found = sdat.file_data(file_id).is_ok();
            assert_eq!(found, usize::from(file_id) < sdat.fat().len());
        }
    }
    let _ = SdatIndex::head_len(&damaged);
}
