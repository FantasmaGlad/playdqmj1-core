#![no_main]

use std::hint::black_box;

use libfuzzer_sys::fuzz_target;
use playdqmj1_core::save::{
    CHECKSUM_START_OFFSET, SAVE_FLASH_SIZE, SAVE_SLOT_SIZE, SaveError, SaveImage, SaveSlot,
    compute_slot_checksum, decode_save_text,
};

fn edited_slot(edits: &[u8]) -> Result<Vec<u8>, SaveError> {
    let mut bytes = SaveSlot::empty().to_bytes()?;
    for &[low, high, value] in edits.as_chunks::<3>().0 {
        let at = usize::from(u16::from_le_bytes([low, high])) % bytes.len();
        bytes[at] = value;
    }
    Ok(bytes)
}

fn check_round_trip(bytes: &[u8], slot: &SaveSlot) {
    assert_eq!(slot.to_bytes().as_deref(), Ok(bytes));
    let mut refreshed = slot.clone();
    refreshed.refresh_checksum();
    assert_eq!(&refreshed, slot);
    let time = slot.header.play_time();
    let clock = u32::from(time.minutes) << 12 | u32::from(time.seconds) << 6;
    let bits = u32::from(time.hours) << 18 | clock | u32::from(time.frames);
    assert_eq!(bits, slot.header.play_time_bits);
    black_box(decode_save_text(&slot.payload[..64]));
}

fn check_image(offset: usize, slot: &SaveSlot) {
    let mut image = SaveImage::blank_flash();
    let written = image.write_slot_at(offset, slot);
    let read = image.read_slot_at(offset);
    assert_eq!(written.is_ok(), read.is_ok());
    if let Ok(read) = read {
        assert_eq!(&read, slot);
    }
    let found = image.find_valid_slots();
    let ends = found.iter().map(|(at, _)| at + SAVE_SLOT_SIZE);
    assert!(
        ends.zip(&found[1.min(found.len())..])
            .all(|(end, (next, _))| end <= *next)
    );
    if written.is_ok() && offset.is_multiple_of(0x100) {
        assert!(found.iter().any(|(at, _)| *at == offset));
    }
    assert_eq!(SaveImage::parse(image.as_bytes()).as_ref(), Ok(&image));
}

fuzz_target!(|data: &[u8]| {
    let _ = compute_slot_checksum(data);
    let _ = SaveSlot::parse(data);
    let [mode, low, high, edits @ ..] = data else {
        return;
    };
    let Ok(mut bytes) = edited_slot(edits) else {
        return;
    };
    if mode & 1 == 0
        && let Some(checksum) = compute_slot_checksum(&bytes)
    {
        bytes[12..16].copy_from_slice(&checksum.to_le_bytes());
    }
    let Ok(slot) = SaveSlot::parse(&bytes) else {
        return;
    };
    check_round_trip(&bytes, &slot);
    let _ = SaveSlot::parse(&bytes[..CHECKSUM_START_OFFSET]);
    if mode & 2 == 0 {
        let offset = usize::from(u16::from_le_bytes([*low, *high])) << 3;
        check_image(offset % (SAVE_FLASH_SIZE + 8), &slot);
    }
});
