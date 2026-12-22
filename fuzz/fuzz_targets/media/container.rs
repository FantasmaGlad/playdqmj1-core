#[derive(Debug, Clone, Copy)]
pub struct Seeds<'a> {
    bytes: &'a [u8],
}

impl<'a> Seeds<'a> {
    pub const fn new(bytes: &'a [u8]) -> Self {
        Self { bytes }
    }

    pub fn byte(&mut self) -> u8 {
        let Some((&first, rest)) = self.bytes.split_first() else {
            return 0;
        };
        self.bytes = rest;
        first
    }

    pub fn count(&mut self, max: u8) -> usize {
        usize::from(1 + self.byte() % max)
    }

    pub fn take(&mut self, len: usize) -> Vec<u8> {
        (0..len).map(|_| self.byte()).collect()
    }

    pub fn name(&mut self) -> Vec<u8> {
        let letter = 1 + self.byte() % 0xFF;
        vec![letter; self.count(16)]
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Damage<'a> {
    edits: &'a [[u8; 3]],
    cut: usize,
}

impl<'a> Damage<'a> {
    pub fn split(data: &'a [u8]) -> Option<(Self, Seeds<'a>)> {
        let (&control, rest) = data.split_first()?;
        let (edits, rest) = rest.split_at_checked(usize::from(control & 3) * 3)?;
        let damage = Self {
            edits: edits.as_chunks().0,
            cut: usize::from(control >> 2 & 7) * usize::from(control >> 5 & 1),
        };
        Some((damage, Seeds::new(rest)))
    }

    pub fn apply(&self, mut bytes: Vec<u8>) -> Vec<u8> {
        for &[low, high, value] in self.edits {
            let at = usize::from(u16::from_le_bytes([low, high])) % bytes.len();
            bytes[at] = value;
        }
        bytes.truncate(bytes.len().saturating_sub(self.cut));
        bytes
    }
}

pub fn len_u32(len: usize) -> [u8; 4] {
    u32::try_from(len).unwrap_or(u32::MAX).to_le_bytes()
}

pub fn len_u16(len: usize) -> [u8; 2] {
    u16::try_from(len).unwrap_or(u16::MAX).to_le_bytes()
}

pub fn put(out: &mut [u8], at: usize, value: &[u8]) {
    out[at..at + value.len()].copy_from_slice(value);
}

pub fn sized_block(magic: &[u8; 4], body: &[u8]) -> Vec<u8> {
    [magic, &len_u32(8 + body.len())[..], body].concat()
}

pub fn header(magic: &[u8; 4], total_len: usize, block_count: usize) -> Vec<u8> {
    [
        magic,
        &0xFEFFu16.to_le_bytes()[..],
        &0x0100u16.to_le_bytes(),
        &len_u32(total_len),
        &len_u16(16),
        &len_u16(block_count),
    ]
    .concat()
}

pub fn container(magic: &[u8; 4], blocks: &[Vec<u8>]) -> Vec<u8> {
    let first = 16 + blocks.len() * 4;
    let total = first + blocks.iter().map(Vec::len).sum::<usize>();
    let mut out = header(magic, total, blocks.len());
    let mut start = first;
    for block in blocks {
        out.extend_from_slice(&len_u32(start));
        start += block.len();
    }
    out.extend(blocks.concat());
    out
}

pub const fn dictionary_len(count: usize, record_size: usize) -> usize {
    12 + count * (record_size + 16)
}

pub fn dictionary(names: &[Vec<u8>], records: &[Vec<u8>]) -> Vec<u8> {
    let record_size = records.first().map_or(0, Vec::len);
    let mut out = vec![0, names.len().to_le_bytes()[0]];
    out.extend_from_slice(&len_u16(dictionary_len(names.len(), record_size)));
    out.extend_from_slice(&[8, 0, 8, 0]);
    out.extend_from_slice(&len_u16(record_size));
    out.extend_from_slice(&len_u16(4 + names.len() * record_size));
    out.extend(records.concat());
    for name in names {
        let start = out.len();
        out.extend_from_slice(name);
        out.resize(start + 16, 0);
    }
    out
}

pub fn offset_dictionary(names: &[Vec<u8>], first: usize, items: &[Vec<u8>]) -> Vec<u8> {
    let mut offset = first;
    let records: Vec<_> = items
        .iter()
        .map(|item| {
            let record = len_u32(offset).to_vec();
            offset += item.len();
            record
        })
        .collect();
    dictionary(names, &records)
}
