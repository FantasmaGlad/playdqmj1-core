use playdqmj1_save::{
    PlayTime, SAVE_FLASH_SIZE, SAVE_SLOT_SIZE, SAVE_SLOT_STRIDE, SaveError, SaveImage, SaveSlot,
    compute_slot_checksum,
};

#[test]
fn round_trips_save_slot_and_flash_image() -> Result<(), SaveError> {
    let mut slot = SaveSlot::empty();
    slot.header.play_time_bits = 0x4900;
    slot.payload[0..4].copy_from_slice(&0x1234_5678u32.to_le_bytes());
    slot.payload[4..8].copy_from_slice(&0x0000_0001u32.to_le_bytes());
    slot.refresh_checksum();
    assert_eq!(slot.header.checksum, 0x1234_5679);

    let encoded = slot.to_bytes()?;
    assert_eq!(encoded.len(), SAVE_SLOT_SIZE);
    let parsed = SaveSlot::parse(&encoded)?;
    assert_eq!(parsed, slot);

    let mut image = SaveImage::blank_flash();
    assert_eq!(image.as_bytes().len(), SAVE_FLASH_SIZE);
    image.write_slot_at(0, &slot)?;
    image.write_slot_at(SAVE_SLOT_STRIDE, &slot)?;
    let reloaded = SaveImage::parse(image.as_bytes())?;
    let valid = reloaded.find_valid_slots();
    assert_eq!(valid.len(), 2);
    assert_eq!(valid[0].0, 0);
    assert_eq!(valid[1].0, SAVE_SLOT_STRIDE);
    assert_eq!(valid[0].1, slot);
    Ok(())
}

#[test]
fn slots_follow_each_other_at_the_next_flash_page() -> Result<(), SaveError> {
    assert_eq!(SAVE_SLOT_STRIDE, 0xA700);
    let mut image = SaveImage::blank_flash();
    let slots = SAVE_FLASH_SIZE / SAVE_SLOT_STRIDE;
    for index in 0..slots {
        image.write_slot_at(index * SAVE_SLOT_STRIDE, &SaveSlot::empty())?;
    }
    let offsets = [0, 0xA700, 0x14E00, 0x1F500, 0x29C00, 0x34300];
    assert_eq!(slot_offsets(image.as_bytes())?, offsets);

    let mut played = SaveImage::blank_flash();
    played.write_slot_at(SAVE_SLOT_STRIDE, &SaveSlot::empty())?;
    assert_eq!(slot_offsets(played.as_bytes())?, [0xA700]);
    Ok(())
}

#[test]
fn the_play_time_counts_frames_then_seconds_minutes_and_hours() {
    let read = |bits| {
        let mut slot = SaveSlot::empty();
        slot.header.play_time_bits = bits;
        slot.header.play_time()
    };
    let time = |hours, minutes, seconds, frames| PlayTime {
        frames,
        seconds,
        minutes,
        hours,
    };
    assert_eq!(read(0x4900), time(0, 4, 36, 0));
    let last = 9_999 << 18 | 0x3B << 12 | 0x3B << 6 | 0x3B;
    assert_eq!(read(last), time(9_999, 59, 59, 59));
    assert_eq!(read(u32::MAX), time(0x3FFF, 63, 63, 63));
}

#[test]
fn every_header_field_survives_a_rewrite() -> Result<(), SaveError> {
    let mut slot = SaveSlot::empty();
    let mut next = 0u8;
    let mut fill = |bytes: &mut [u8]| {
        for byte in bytes {
            next += 1;
            *byte = next;
        }
    };
    let mut play_time = [0; 4];
    fill(&mut slot.header.rtc_date_raw);
    fill(&mut slot.header.rtc_time_raw);
    fill(&mut play_time);
    fill(&mut slot.header.summary_tail);
    slot.header.play_time_bits = u32::from_le_bytes(play_time);
    for (value, byte) in (0..=250u8).cycle().zip(&mut slot.payload) {
        *byte = value;
    }
    slot.refresh_checksum();

    let encoded = slot.to_bytes()?;
    assert!(encoded[0x10..0x70].iter().copied().eq(1..=0x60));
    assert_eq!(encoded[0x70..], slot.payload);
    assert_eq!(SaveSlot::parse(&encoded)?, slot);
    Ok(())
}

#[test]
fn a_slot_declares_its_own_size() -> Result<(), SaveError> {
    let encoded = SaveSlot::empty().to_bytes()?;
    for actual in [0, 1, 0xA643, 0xA645, u32::MAX] {
        let mut resized = encoded.clone();
        resized[8..12].copy_from_slice(&actual.to_le_bytes());
        assert_eq!(
            SaveSlot::parse(&resized),
            Err(SaveError::InvalidDeclaredSize {
                expected: 0xA644,
                actual,
            })
        );
    }
    Ok(())
}

fn stamp_slot(image: &mut [u8], offset: usize) -> Result<(), SaveError> {
    let empty = SaveSlot::empty().to_bytes()?;
    image[offset..offset + 12].copy_from_slice(&empty[..12]);
    let checksum = compute_slot_checksum(&image[offset..]).ok_or(SaveError::InvalidLength {
        expected: SAVE_SLOT_SIZE,
        actual: image.len() - offset,
    })?;
    image[offset + 12..offset + 16].copy_from_slice(&checksum.to_le_bytes());
    Ok(())
}

fn slot_offsets(image: &[u8]) -> Result<Vec<usize>, SaveError> {
    let slots = SaveImage::parse(image)?.find_valid_slots();
    Ok(slots.into_iter().map(|(offset, _)| offset).collect())
}

#[test]
fn listed_save_slots_never_overlap() -> Result<(), SaveError> {
    let mut nested = vec![0; SAVE_FLASH_SIZE];
    for offset in [0x300, 0x100, 0] {
        stamp_slot(&mut nested, offset)?;
    }
    for offset in [0, 0x100, 0x300] {
        SaveImage::parse(&nested)?.read_slot_at(offset)?;
    }
    assert_eq!(slot_offsets(&nested)?, [0]);

    let mut adjacent = vec![0; SAVE_FLASH_SIZE];
    for offset in [0x200, 0xA900, 0x15000] {
        stamp_slot(&mut adjacent, offset)?;
    }
    assert_eq!(slot_offsets(&adjacent)?, [0x200, 0xA900, 0x15000]);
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
