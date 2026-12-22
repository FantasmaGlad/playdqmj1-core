use crate::error::FormatError;
use crate::g2d::nclr::ColorDepth;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RawTiles<'a> {
    pub depth: ColorDepth,
    bytes: &'a [u8],
}

impl<'a> RawTiles<'a> {
    pub fn parse(bytes: &'a [u8], depth: ColorDepth) -> Result<Self, FormatError> {
        let stride = match depth {
            ColorDepth::Bpp4 => 32,
            ColorDepth::Bpp8 => 64,
        };
        if bytes.is_empty() || !bytes.len().is_multiple_of(stride) {
            return Err(FormatError::InvalidAlignment {
                table: "RawTiles",
                size: bytes.len(),
                stride,
            });
        }
        Ok(Self { depth, bytes })
    }

    pub fn tile_count(&self) -> usize {
        let stride = match self.depth {
            ColorDepth::Bpp4 => 32,
            ColorDepth::Bpp8 => 64,
        };
        self.bytes.len() / stride
    }

    pub fn as_bytes(&self) -> &'a [u8] {
        self.bytes
    }
}
