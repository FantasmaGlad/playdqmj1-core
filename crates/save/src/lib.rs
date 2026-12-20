#![no_std]

extern crate alloc;

pub mod checksum;
pub mod error;
pub mod slot;

pub use checksum::{
    CHECKSUM_BYTE_LEN, CHECKSUM_START_OFFSET, CHECKSUM_WORD_COUNT, compute_slot_checksum,
};
pub use error::SaveError;
pub use playdqmj1_formats::decode_string as decode_save_text;
pub use slot::{
    PlayTime, SAVE_FLASH_SIZE, SAVE_MAGIC, SAVE_PAGE_STRIDE, SAVE_SECTOR_STRIDE, SAVE_SLOT_SIZE,
    SAVE_VERSION, SaveHeader, SaveImage, SaveSlot,
};
