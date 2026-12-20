use playdqmj1_save::{
    SAVE_FLASH_SIZE, SAVE_SECTOR_STRIDE, SAVE_SLOT_SIZE, SaveError, SaveImage, SaveSlot,
};

#[test]
fn round_trips_save_slot_and_flash_image() -> Result<(), SaveError> {
    let mut slot = SaveSlot::empty();
    slot.header.play_time_bits = 0x2D | (0x20 << 6) | (0x0C << 12);
    slot.payload[0..4].copy_from_slice(&0x1234_5678u32.to_le_bytes());
    slot.payload[4..8].copy_from_slice(&0x0000_0001u32.to_le_bytes());
    slot.refresh_checksum();
    assert_eq!(slot.header.checksum, 0x1234_5679);

    let encoded = slot.to_bytes()?;
    assert_eq!(encoded.len(), SAVE_SLOT_SIZE);
    let parsed = SaveSlot::parse(&encoded)?;
    assert_eq!(parsed, slot);
    let pt = parsed.header.play_time();
    assert_eq!((pt.hours, pt.minutes, pt.seconds), (12, 32, 45));

    let mut image = SaveImage::blank_flash();
    assert_eq!(image.as_bytes().len(), SAVE_FLASH_SIZE);
    image.write_slot_at(0, &slot)?;
    image.write_slot_at(SAVE_SECTOR_STRIDE, &slot)?;
    let reloaded = SaveImage::parse(image.as_bytes())?;
    let valid = reloaded.find_valid_slots();
    assert_eq!(valid.len(), 2);
    assert_eq!(valid[0].0, 0);
    assert_eq!(valid[1].0, SAVE_SECTOR_STRIDE);
    assert_eq!(valid[0].1, slot);
    Ok(())
}

#[test]
fn rejects_corrupt_save_slots_without_panicking() -> Result<(), SaveError> {
    let slot = SaveSlot::empty();
    let mut encoded = slot.to_bytes()?;
    encoded[0x70] ^= 0x01;
    assert!(matches!(
        SaveSlot::parse(&encoded),
        Err(SaveError::ChecksumMismatch { .. })
    ));

    let mut bad_magic = slot.to_bytes()?;
    bad_magic[0] = b'X';
    assert!(matches!(
        SaveSlot::parse(&bad_magic),
        Err(SaveError::InvalidMagic { .. })
    ));

    let mut bad_ver = slot.to_bytes()?;
    bad_ver[4] ^= 0x01;
    assert!(matches!(
        SaveSlot::parse(&bad_ver),
        Err(SaveError::UnsupportedVersion { .. })
    ));

    assert!(matches!(
        SaveSlot::parse(&[0u8; 16]),
        Err(SaveError::InvalidLength { .. })
    ));
    assert!(matches!(
        SaveImage::parse(&[0u8; 16]),
        Err(SaveError::InvalidLength { .. })
    ));
    Ok(())
}
