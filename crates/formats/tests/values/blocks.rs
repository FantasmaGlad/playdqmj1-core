use crate::Fault;

pub fn word(value: usize) -> Result<[u8; 4], Fault> {
    Ok(u32::try_from(value)?.to_le_bytes())
}

pub fn half(value: usize) -> Result<[u8; 2], Fault> {
    Ok(u16::try_from(value)?.to_le_bytes())
}

pub fn nitro_file(magic: [u8; 4], block: &[u8]) -> Result<Vec<u8>, Fault> {
    let mut file = magic.to_vec();
    file.extend([0xFF, 0xFE, 1, 0]);
    file.extend(word(20 + block.len())?);
    file.extend([16, 0, 1, 0]);
    file.extend(word(20)?);
    file.extend(block);
    Ok(file)
}

pub fn dictionary_len(count: usize) -> usize {
    12 + count * 20
}

pub fn dictionary(entries: &[(&str, usize)]) -> Result<Vec<u8>, Fault> {
    let mut out = vec![
        0,
        u8::try_from(entries.len())?,
        0,
        0,
        0,
        0,
        8,
        0,
        4,
        0,
        0,
        0,
    ];
    for (_, offset) in entries {
        out.extend(word(*offset)?);
    }
    for (name, _) in entries {
        let start = out.len();
        out.extend(name.as_bytes());
        out.resize(start + 16, 0);
    }
    assert_eq!(out.len(), dictionary_len(entries.len()));
    Ok(out)
}
