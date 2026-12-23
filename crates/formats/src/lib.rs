#![no_std]

extern crate alloc;

pub mod audio;
pub mod cast;
pub mod error;
pub mod g2d;
pub mod g3d;
pub mod interface;
pub mod nitro;
pub mod staging;
pub mod tables;
pub mod text;

pub use error::FormatError;
pub use tables::MagicTable;
pub use text::{
    MessageSections, MessageTable, TextCommand, TextToken, TextTokens, decode_char, decode_string,
    encode_char, encode_string,
};
