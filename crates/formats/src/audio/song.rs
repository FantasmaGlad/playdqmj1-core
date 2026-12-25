use alloc::vec::Vec;

use crate::audio::sbnk::Sbnk;
use crate::audio::sseq::Sseq;
use crate::audio::swar::Swar;
use crate::audio::{
    FAT_MAGIC, FILE_MAGIC, FileLen, INFO_MAGIC, PlayerInfo, SDAT_HEADER_LEN, SDAT_MAGIC,
    SYMB_MAGIC, SeqInfo, WAVE_ARCHIVES, word,
};
use crate::error::FormatError;

const VERSION: u16 = 0x0100;
const HEADER_SIZE: u16 = 0x40;
const LISTS_START: usize = 0x40;
const LIST_COUNT: usize = 8;
const FAT_ENTRY_LEN: usize = 16;
const FAT_TABLE_START: usize = 12;
const FILE_HEADER_LEN: usize = 16;
const FILE_ALIGNMENT: usize = 0x20;
const NO_ARCHIVE: u16 = u16::MAX;
const SEQUENCE_FILE: u16 = 0;
const BANK_FILE: u16 = 1;
const FIRST_WAVE_FILE: u16 = 2;
const SEQUENCE_LEN: usize = 12;
const BANK_LEN: usize = 12;
const WAVE_ARCHIVE_LEN: usize = 4;
const PLAYER_LEN: usize = 8;
const LAST_PLAYER: u8 = 31;

type List<T> = Vec<Option<T>>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NamedFile<'a> {
    pub name: Option<&'a str>,
    pub data: &'a [u8],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SongArchive<'a> {
    pub sequence: NamedFile<'a>,
    pub info: SeqInfo,
    pub bank: NamedFile<'a>,
    pub wave_archives: [Option<NamedFile<'a>>; WAVE_ARCHIVES],
    pub player: PlayerInfo,
    pub player_name: Option<&'a str>,
}

impl SongArchive<'_> {
    pub fn encoded_len(&self) -> Result<usize, FormatError> {
        self.layout().map(|layout| layout.len.get())
    }

    pub fn to_bytes(&self) -> Result<Vec<u8>, FormatError> {
        self.check()?;
        let layout = self.layout()?;
        let mut out = layout.open()?;
        if layout.info > SDAT_HEADER_LEN {
            out.extend(symbol_block(&self.names())?);
        }
        out.extend(self.info_block()?);
        out.extend(FAT_MAGIC);
        out.extend(word("SDAT_FAT", layout.files - layout.fat)?);
        out.extend(word("SDAT_FAT", layout.places.len())?);
        for (&place, file) in layout.places.iter().zip(self.files()) {
            out.extend(word("SDAT_FAT", place)?);
            out.extend(word("SDAT_FAT", file.len())?);
            out.extend([0; 8]);
        }
        out.extend(FILE_MAGIC);
        out.extend(word("SDAT_FILE", layout.len.get() - layout.files)?);
        out.extend(word("SDAT_FILE", layout.places.len())?);
        for (&place, file) in layout.places.iter().zip(self.files()) {
            out.resize(place, 0);
            out.extend(file);
        }
        out.resize(layout.len.get(), 0);
        Ok(out)
    }

    fn check(&self) -> Result<(), FormatError> {
        if self.info.player_id > LAST_PLAYER {
            return Err(FormatError::InvalidField {
                table: "SDAT_INFO",
                record: 0,
                field: "player_id",
                value: usize::from(self.info.player_id),
                max: usize::from(LAST_PLAYER),
            });
        }
        Sseq::parse(self.sequence.data)?;
        Sbnk::parse(self.bank.data)?;
        for archive in self.wave_archives.iter().flatten() {
            Swar::parse(archive.data)?;
        }
        Ok(())
    }

    fn files(&self) -> impl Iterator<Item = &[u8]> {
        [self.sequence.data, self.bank.data]
            .into_iter()
            .chain(self.wave_archives.iter().flatten().map(|file| file.data))
    }

    fn layout(&self) -> Result<Layout, FormatError> {
        let names = self.names();
        let entries: usize = names.iter().map(Vec::len).sum();
        let lists_end = LISTS_START + (LIST_COUNT + entries) * 4;
        let mut present = names.iter().flatten().flatten().peekable();
        let info = if present.peek().is_some() {
            let end = present.fold(SDAT_HEADER_LEN + lists_end, |end, name| {
                end.saturating_add(name.len()).saturating_add(1)
            });
            FileLen::new("SDAT_SYMB", align(end, 4))?.get()
        } else {
            SDAT_HEADER_LEN
        };
        let waves = self.wave_archives.iter().flatten().count();
        let records = SEQUENCE_LEN + BANK_LEN + waves * WAVE_ARCHIVE_LEN + PLAYER_LEN;
        let fat = info + lists_end + records;
        let files = fat + FAT_TABLE_START + self.files().count() * FAT_ENTRY_LEN;
        let mut end = align(files + FILE_HEADER_LEN, FILE_ALIGNMENT);
        let mut places = Vec::new();
        for file in self.files() {
            places.push(end);
            end = align(end.saturating_add(file.len()), FILE_ALIGNMENT);
        }
        Ok(Layout {
            info,
            fat,
            files,
            places,
            len: FileLen::new("SDAT", end)?,
        })
    }

    fn names(&self) -> [List<&str>; LIST_COUNT] {
        let waves = self.wave_archives.iter().flatten();
        [
            Vec::from([self.sequence.name]),
            Vec::new(),
            Vec::from([self.bank.name]),
            waves.map(|file| file.name).collect(),
            self.on_its_player(self.player_name),
            Vec::new(),
            Vec::new(),
            Vec::new(),
        ]
    }

    fn info_block(&self) -> Result<Vec<u8>, FormatError> {
        let info = self.info;
        let mut sequence = [0; SEQUENCE_LEN];
        sequence[..2].copy_from_slice(&SEQUENCE_FILE.to_le_bytes());
        sequence[6..10].copy_from_slice(&[
            info.volume,
            info.channel_priority,
            info.player_priority,
            info.player_id,
        ]);
        let mut bank = [0; BANK_LEN];
        bank[..2].copy_from_slice(&BANK_FILE.to_le_bytes());
        let present = self.wave_archives.iter().map(Option::is_some);
        let mut archives = 0u16..;
        for (slot, present) in bank[4..].as_chunks_mut().0.iter_mut().zip(present) {
            let id = if present { archives.next() } else { None };
            *slot = id.unwrap_or(NO_ARCHIVE).to_le_bytes();
        }
        let waves = (FIRST_WAVE_FILE..)
            .zip(self.wave_archives.iter().flatten())
            .map(|(file, _)| Some(u32::from(file).to_le_bytes().to_vec()));
        let mut player = [0; PLAYER_LEN];
        player[..2].copy_from_slice(&self.player.sequences.to_le_bytes());
        player[2..4].copy_from_slice(&self.player.voices.to_le_bytes());
        player[4..].copy_from_slice(&self.player.heap.to_le_bytes());
        record_block(&[
            Vec::from([Some(sequence.to_vec())]),
            Vec::new(),
            Vec::from([Some(bank.to_vec())]),
            waves.collect(),
            self.on_its_player(Some(player.to_vec())),
            Vec::new(),
            Vec::new(),
            Vec::new(),
        ])
    }

    fn on_its_player<T>(&self, value: Option<T>) -> List<T> {
        let mut list: List<T> = (0..self.info.player_id).map(|_| None).collect();
        list.push(value);
        list
    }
}

#[derive(Debug)]
struct Layout {
    info: usize,
    fat: usize,
    files: usize,
    places: Vec<usize>,
    len: FileLen,
}

impl Layout {
    fn open(&self) -> Result<Vec<u8>, FormatError> {
        let symbols = self.info - SDAT_HEADER_LEN;
        let (symbols_at, block_count) = if symbols == 0 {
            (0, 3)
        } else {
            (SDAT_HEADER_LEN, 4)
        };
        let mut out = self.len.open(SDAT_MAGIC, VERSION, HEADER_SIZE, block_count);
        for (offset, size) in [
            (symbols_at, symbols),
            (self.info, self.fat - self.info),
            (self.fat, self.files - self.fat),
            (self.files, self.len.get() - self.files),
        ] {
            out.extend(word("SDAT", offset)?);
            out.extend(word("SDAT", size)?);
        }
        out.resize(SDAT_HEADER_LEN, 0);
        Ok(out)
    }
}

fn align(end: usize, to: usize) -> usize {
    end.checked_next_multiple_of(to).unwrap_or(usize::MAX)
}

fn open_block(magic: [u8; 4]) -> Vec<u8> {
    let mut out = magic.to_vec();
    out.resize(LISTS_START, 0);
    out
}

fn put(out: &mut [u8], at: usize, value: usize) -> Result<(), FormatError> {
    out[at..at + 4].copy_from_slice(&word("SDAT", value)?);
    Ok(())
}

fn record_block(lists: &[List<Vec<u8>>; LIST_COUNT]) -> Result<Vec<u8>, FormatError> {
    let mut out = open_block(INFO_MAGIC);
    for (index, list) in lists.iter().enumerate() {
        let start = out.len();
        put(&mut out, 8 + index * 4, start)?;
        out.extend(word("SDAT_INFO", list.len())?);
        out.resize(start + 4 + list.len() * 4, 0);
        for (entry, record) in list.iter().enumerate() {
            if let Some(record) = record {
                let at = out.len();
                put(&mut out, start + 4 + entry * 4, at)?;
                out.extend(record);
            }
        }
    }
    let len = out.len();
    put(&mut out, 4, len)?;
    Ok(out)
}

fn symbol_block(lists: &[List<&str>; LIST_COUNT]) -> Result<Vec<u8>, FormatError> {
    let mut out = open_block(SYMB_MAGIC);
    let entries: usize = lists.iter().map(|list| 1 + list.len()).sum();
    let mut names = Vec::new();
    let names_at = LISTS_START + entries * 4;
    for (index, list) in lists.iter().enumerate() {
        let start = out.len();
        put(&mut out, 8 + index * 4, start)?;
        out.extend(word("SDAT_SYMB", list.len())?);
        for (record, name) in list.iter().enumerate() {
            let Some(name) = name else {
                out.extend([0; 4]);
                continue;
            };
            check_name(name, record)?;
            out.extend(word("SDAT_SYMB", names_at + names.len())?);
            names.extend(name.as_bytes());
            names.push(0);
        }
    }
    out.extend(names);
    out.resize(out.len().next_multiple_of(4), 0);
    let len = out.len();
    put(&mut out, 4, len)?;
    Ok(out)
}

fn check_name(name: &str, record: usize) -> Result<(), FormatError> {
    let printable = |byte: u8| byte == b' ' || byte.is_ascii_graphic();
    if name.is_empty() || !name.bytes().all(printable) {
        return Err(FormatError::InvalidName {
            table: "SDAT_SYMB",
            record,
        });
    }
    Ok(())
}
