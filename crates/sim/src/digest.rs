#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Fnv1a64(u64);

impl Fnv1a64 {
    pub const fn new() -> Self {
        Self(0xCBF2_9CE4_8422_2325)
    }

    pub fn write(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.0 = (self.0 ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01B3);
        }
    }

    pub fn write_halves(&mut self, values: &[u16]) {
        for value in values {
            self.write(&value.to_le_bytes());
        }
    }

    pub fn write_words(&mut self, values: &[u32]) {
        for value in values {
            self.write(&value.to_le_bytes());
        }
    }

    pub const fn finish(self) -> u64 {
        self.0
    }
}
