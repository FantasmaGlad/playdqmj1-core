use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::error::{NdsError, read_u16_le, read_u32_le, slice_range};
use crate::header::TableRange;

pub const FAT_ENTRY_SIZE: usize = 8;
pub const FNT_MAIN_ENTRY_SIZE: usize = 8;
pub const MAX_FAT_ENTRIES: usize = 65_536;
pub const MAX_FNT_DIRS: usize = 4_096;
pub const MAX_DIR_DEPTH: usize = 32;
pub const ROOT_DIR_ID: u16 = 0xF000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FatEntry {
    pub start: u32,
    pub end: u32,
}

impl FatEntry {
    pub fn len(&self) -> usize {
        self.end.saturating_sub(self.start) as usize
    }

    pub fn is_empty(&self) -> bool {
        self.start >= self.end
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NitroEntry {
    pub file_id: u16,
    pub path: String,
    pub fat: FatEntry,
}

#[derive(Debug, Clone, Copy)]
struct FntDirEntry {
    subtable_offset: u32,
    first_file_id: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NitroIndex {
    fat: Vec<FatEntry>,
    entries: Vec<NitroEntry>,
    by_path: Vec<u32>,
}

impl NitroIndex {
    pub fn from_tables(fnt: &[u8], fat_table: &[u8], rom_len: usize) -> Result<Self, NdsError> {
        let fat = parse_fat(fat_table, rom_len)?;
        let dirs = parse_fnt_main(fnt)?;
        let mut visited = vec![false; dirs.len()];
        let mut entries = Vec::new();
        let mut walker = FntWalker {
            fnt,
            fat: &fat,
            dirs: &dirs,
            visited: &mut visited,
            entries: &mut entries,
            path_bytes: 0,
        };
        walker.walk(ROOT_DIR_ID, "", 0)?;
        Ok(Self {
            by_path: sort_by_path(&entries),
            fat,
            entries,
        })
    }

    pub fn fat(&self) -> &[FatEntry] {
        &self.fat
    }

    pub fn entries(&self) -> &[NitroEntry] {
        &self.entries
    }

    pub fn entry_by_path(&self, path: &str) -> Option<&NitroEntry> {
        let path_of = |idx: &u32| self.entries[*idx as usize].path.as_str();
        let after = self.by_path.partition_point(|idx| path_of(idx) <= path);
        let last = self.by_path[..after].last()?;
        (path_of(last) == path).then(|| &self.entries[*last as usize])
    }

    pub fn file_range(&self, file_id: usize) -> Result<FatEntry, NdsError> {
        self.fat
            .get(file_id)
            .copied()
            .ok_or(NdsError::InvalidFileId {
                file_id,
                fat_count: self.fat.len(),
            })
    }

    pub fn file<'d>(&self, rom: &'d [u8], file_id: usize) -> Result<&'d [u8], NdsError> {
        let entry = self.file_range(file_id)?;
        slice_range(rom, "fat_file", entry.start as usize, entry.len())
    }
}

#[derive(Debug, Clone)]
pub struct NitroFs<'a> {
    rom: &'a [u8],
    index: NitroIndex,
}

impl<'a> NitroFs<'a> {
    pub fn parse(
        rom: &'a [u8],
        name_table: TableRange,
        alloc_table: TableRange,
    ) -> Result<Self, NdsError> {
        let fat_table = slice_range(
            rom,
            "fat",
            alloc_table.offset as usize,
            alloc_table.size as usize,
        )?;
        let fnt = slice_range(
            rom,
            "fnt",
            name_table.offset as usize,
            name_table.size as usize,
        )?;
        let index = NitroIndex::from_tables(fnt, fat_table, rom.len())?;
        Ok(Self { rom, index })
    }

    pub(crate) fn with_index(rom: &'a [u8], index: NitroIndex) -> Self {
        Self { rom, index }
    }

    pub fn index(&self) -> &NitroIndex {
        &self.index
    }

    pub fn into_index(self) -> NitroIndex {
        self.index
    }

    pub fn fat(&self) -> &[FatEntry] {
        self.index.fat()
    }

    pub fn entries(&self) -> &[NitroEntry] {
        self.index.entries()
    }

    pub fn file_by_id(&self, file_id: usize) -> Result<&'a [u8], NdsError> {
        self.index.file(self.rom, file_id)
    }

    pub fn entry_by_path(&self, path: &str) -> Option<&NitroEntry> {
        self.index.entry_by_path(path)
    }

    pub fn file_by_path(&self, path: &str) -> Option<Result<&'a [u8], NdsError>> {
        let entry = self.entry_by_path(path)?;
        Some(self.file_by_id(usize::from(entry.file_id)))
    }
}

fn sort_by_path(entries: &[NitroEntry]) -> Vec<u32> {
    let mut order: Vec<u32> = (0..).zip(entries).map(|(idx, _)| idx).collect();
    order.sort_by_key(|&idx| entries[idx as usize].path.as_str());
    order
}

fn parse_fat(table: &[u8], rom_len: usize) -> Result<Vec<FatEntry>, NdsError> {
    let size = table.len();
    if !size.is_multiple_of(FAT_ENTRY_SIZE) {
        return Err(NdsError::InvalidTableAlignment {
            section: "fat",
            size,
            stride: FAT_ENTRY_SIZE,
        });
    }
    let count = size / FAT_ENTRY_SIZE;
    if count > MAX_FAT_ENTRIES {
        return Err(NdsError::TooManyEntries {
            section: "fat",
            count,
            max: MAX_FAT_ENTRIES,
        });
    }
    let mut entries = Vec::with_capacity(count);
    for idx in 0..count {
        let base = idx * FAT_ENTRY_SIZE;
        let start = read_u32_le(table, base)?;
        let end = read_u32_le(table, base + 4)?;
        if end < start || (end as usize) > rom_len {
            return Err(NdsError::EntryOutOfBounds {
                index: idx,
                offset: start as usize,
                size: end.saturating_sub(start) as usize,
            });
        }
        entries.push(FatEntry { start, end });
    }
    Ok(entries)
}

fn parse_fnt_main(fnt: &[u8]) -> Result<Vec<FntDirEntry>, NdsError> {
    if fnt.len() < FNT_MAIN_ENTRY_SIZE {
        return Err(NdsError::Truncated {
            expected: FNT_MAIN_ENTRY_SIZE,
            actual: fnt.len(),
        });
    }
    let dir_count = usize::from(read_u16_le(fnt, 6)?);
    if dir_count == 0 {
        return Err(NdsError::InvalidDirectoryId(ROOT_DIR_ID));
    }
    if dir_count > MAX_FNT_DIRS {
        return Err(NdsError::TooManyEntries {
            section: "fnt_dirs",
            count: dir_count,
            max: MAX_FNT_DIRS,
        });
    }
    let table_len = dir_count
        .checked_mul(FNT_MAIN_ENTRY_SIZE)
        .ok_or(NdsError::TooManyEntries {
            section: "fnt_dirs",
            count: dir_count,
            max: MAX_FNT_DIRS,
        })?;
    if fnt.len() < table_len {
        return Err(NdsError::Truncated {
            expected: table_len,
            actual: fnt.len(),
        });
    }
    let mut dirs = Vec::with_capacity(dir_count);
    for idx in 0..dir_count {
        let base = idx * FNT_MAIN_ENTRY_SIZE;
        dirs.push(FntDirEntry {
            subtable_offset: read_u32_le(fnt, base)?,
            first_file_id: read_u16_le(fnt, base + 4)?,
        });
    }
    Ok(dirs)
}

struct FntWalker<'a> {
    fnt: &'a [u8],
    fat: &'a [FatEntry],
    dirs: &'a [FntDirEntry],
    visited: &'a mut [bool],
    entries: &'a mut Vec<NitroEntry>,
    path_bytes: usize,
}

struct FntRecord<'a> {
    name: &'a str,
    child_id: Option<u16>,
    end: usize,
}

fn read_record(fnt: &[u8], start: usize) -> Result<Option<FntRecord<'_>>, NdsError> {
    let control = *fnt.get(start).ok_or(NdsError::Truncated {
        expected: start.saturating_add(1),
        actual: fnt.len(),
    })?;
    if control == 0 {
        return Ok(None);
    }
    let name_start = start + 1;
    let name_end = name_start + usize::from(control & 0x7F);
    let raw_name = fnt.get(name_start..name_end).ok_or(NdsError::Truncated {
        expected: name_end,
        actual: fnt.len(),
    })?;
    let name = core::str::from_utf8(raw_name).map_err(|_| NdsError::InvalidFileName)?;
    if name.is_empty() || name.contains(['/', '\\', '\0']) {
        return Err(NdsError::InvalidFileName);
    }
    let is_dir = (control & 0x80) != 0;
    Ok(Some(FntRecord {
        name,
        child_id: is_dir.then(|| read_u16_le(fnt, name_end)).transpose()?,
        end: name_end + if is_dir { 2 } else { 0 },
    }))
}

impl FntWalker<'_> {
    fn enter(&mut self, dir_id: u16) -> Result<FntDirEntry, NdsError> {
        let invalid = NdsError::InvalidDirectoryId(dir_id);
        let idx = dir_id
            .checked_sub(ROOT_DIR_ID)
            .map(usize::from)
            .ok_or(invalid.clone())?;
        let dir = *self.dirs.get(idx).ok_or(invalid)?;
        if core::mem::replace(&mut self.visited[idx], true) {
            return Err(NdsError::DirectoryCycle(dir_id));
        }
        Ok(dir)
    }

    fn walk(&mut self, dir_id: u16, prefix: &str, depth: usize) -> Result<(), NdsError> {
        if depth > MAX_DIR_DEPTH {
            return Err(NdsError::DirectoryDepthExceeded(MAX_DIR_DEPTH));
        }
        let dir = self.enter(dir_id)?;
        let mut pos = dir.subtable_offset as usize;
        let mut next_file_id = Some(dir.first_file_id);
        while let Some(record) = read_record(self.fnt, pos)? {
            pos = record.end;
            if let Some(child_id) = record.child_id {
                let child_prefix = [prefix, record.name, "/"].concat();
                self.walk(child_id, &child_prefix, depth + 1)?;
            } else {
                let file_id = next_file_id.ok_or(too_many_files(MAX_FAT_ENTRIES + 1))?;
                self.add_file(file_id, prefix, record.name)?;
                next_file_id = file_id.checked_add(1);
            }
        }
        Ok(())
    }

    fn add_file(&mut self, file_id: u16, prefix: &str, name: &str) -> Result<(), NdsError> {
        if self.entries.len() >= MAX_FAT_ENTRIES {
            return Err(too_many_files(self.entries.len() + 1));
        }
        let fat = *self
            .fat
            .get(usize::from(file_id))
            .ok_or(NdsError::InvalidFileId {
                file_id: usize::from(file_id),
                fat_count: self.fat.len(),
            })?;
        self.path_bytes += prefix.len() + name.len();
        let max = self.fnt.len().saturating_mul(MAX_DIR_DEPTH);
        if self.path_bytes > max {
            return Err(NdsError::TooManyEntries {
                section: "fnt_path_bytes",
                count: self.path_bytes,
                max,
            });
        }
        self.entries.push(NitroEntry {
            file_id,
            path: [prefix, name].concat(),
            fat,
        });
        Ok(())
    }
}

const fn too_many_files(count: usize) -> NdsError {
    NdsError::TooManyEntries {
        section: "fnt_files",
        count,
        max: MAX_FAT_ENTRIES,
    }
}
