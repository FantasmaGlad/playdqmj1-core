#![no_main]

use libfuzzer_sys::fuzz_target;
use playdqmj1_core::save::{SaveImage, SaveSlot, compute_slot_checksum};

fuzz_target!(|data: &[u8]| {
    let _ = compute_slot_checksum(data);
    if let Ok(slot) = SaveSlot::parse(data) {
        let _ = slot.to_bytes();
    }
    if let Ok(image) = SaveImage::parse(data) {
        let _ = image.find_valid_slots();
    }
});
