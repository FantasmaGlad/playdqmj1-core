pub const CHECKSUM_START_OFFSET: usize = 0x70;
pub const CHECKSUM_WORD_COUNT: usize = 0x2975;
pub const CHECKSUM_BYTE_LEN: usize = CHECKSUM_WORD_COUNT * 4;

pub fn compute_slot_checksum(slot: &[u8]) -> Option<u32> {
    let end = CHECKSUM_START_OFFSET.checked_add(CHECKSUM_BYTE_LEN)?;
    let region = slot.get(CHECKSUM_START_OFFSET..end)?;
    let mut sum = 0u32;
    for &word in region.as_chunks::<4>().0 {
        sum = sum.wrapping_add(u32::from_le_bytes(word));
    }
    Some(sum)
}
