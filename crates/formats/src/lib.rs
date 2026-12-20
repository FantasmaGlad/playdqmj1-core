#![no_std]

extern crate alloc;

pub mod error;
pub mod tables;
pub mod text;

pub use error::FormatError;
pub use tables::MagicTable;
pub use text::{MessageTable, decode_char, decode_string, encode_char, encode_string};
