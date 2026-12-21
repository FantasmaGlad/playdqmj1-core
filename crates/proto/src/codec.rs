use crate::error::ProtoError;

#[derive(Debug)]
pub struct Reader<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    pub const fn new(buf: &'a [u8]) -> Self {
        Self { buf, pos: 0 }
    }

    pub const fn remaining(&self) -> usize {
        self.buf.len().saturating_sub(self.pos)
    }

    pub fn read_slice(&mut self, len: usize) -> Result<&'a [u8], ProtoError> {
        let end = self.pos.checked_add(len).ok_or(ProtoError::Truncated {
            expected: usize::MAX,
            actual: self.buf.len(),
        })?;
        let slice = self.buf.get(self.pos..end).ok_or(ProtoError::Truncated {
            expected: end,
            actual: self.buf.len(),
        })?;
        self.pos = end;
        Ok(slice)
    }

    pub fn read_array<const N: usize>(&mut self) -> Result<[u8; N], ProtoError> {
        let slice = self.read_slice(N)?;
        let mut out = [0u8; N];
        out.copy_from_slice(slice);
        Ok(out)
    }

    pub fn read_u8(&mut self) -> Result<u8, ProtoError> {
        Ok(self.read_array::<1>()?[0])
    }

    pub fn read_i8(&mut self) -> Result<i8, ProtoError> {
        Ok(i8::from_le_bytes(self.read_array::<1>()?))
    }

    pub fn read_bool(&mut self) -> Result<bool, ProtoError> {
        match self.read_u8()? {
            0 => Ok(false),
            1 => Ok(true),
            other => Err(ProtoError::InvalidBool(other)),
        }
    }

    pub fn read_u16(&mut self) -> Result<u16, ProtoError> {
        Ok(u16::from_le_bytes(self.read_array::<2>()?))
    }

    pub fn read_i16(&mut self) -> Result<i16, ProtoError> {
        Ok(i16::from_le_bytes(self.read_array::<2>()?))
    }

    pub fn read_u32(&mut self) -> Result<u32, ProtoError> {
        Ok(u32::from_le_bytes(self.read_array::<4>()?))
    }

    pub fn read_u64(&mut self) -> Result<u64, ProtoError> {
        Ok(u64::from_le_bytes(self.read_array::<8>()?))
    }

    pub fn finish(self) -> Result<(), ProtoError> {
        let remaining = self.remaining();
        if remaining != 0 {
            return Err(ProtoError::TrailingBytes { remaining });
        }
        Ok(())
    }
}

#[derive(Debug)]
pub struct Writer<'a> {
    buf: &'a mut [u8],
    pos: usize,
}

impl<'a> Writer<'a> {
    pub fn new(buf: &'a mut [u8]) -> Self {
        Self { buf, pos: 0 }
    }

    pub const fn written(&self) -> usize {
        self.pos
    }

    pub fn write_slice(&mut self, bytes: &[u8]) -> Result<(), ProtoError> {
        let available = self.buf.len();
        let end = self
            .pos
            .checked_add(bytes.len())
            .ok_or(ProtoError::BufferTooSmall {
                required: usize::MAX,
                available,
            })?;
        let dst = self
            .buf
            .get_mut(self.pos..end)
            .ok_or(ProtoError::BufferTooSmall {
                required: end,
                available,
            })?;
        dst.copy_from_slice(bytes);
        self.pos = end;
        Ok(())
    }

    pub fn write_u8(&mut self, value: u8) -> Result<(), ProtoError> {
        self.write_slice(&[value])
    }

    pub fn write_i8(&mut self, value: i8) -> Result<(), ProtoError> {
        self.write_slice(&value.to_le_bytes())
    }

    pub fn write_bool(&mut self, value: bool) -> Result<(), ProtoError> {
        self.write_u8(u8::from(value))
    }

    pub fn write_u16(&mut self, value: u16) -> Result<(), ProtoError> {
        self.write_slice(&value.to_le_bytes())
    }

    pub fn write_i16(&mut self, value: i16) -> Result<(), ProtoError> {
        self.write_slice(&value.to_le_bytes())
    }

    pub fn write_u32(&mut self, value: u32) -> Result<(), ProtoError> {
        self.write_slice(&value.to_le_bytes())
    }

    pub fn write_u64(&mut self, value: u64) -> Result<(), ProtoError> {
        self.write_slice(&value.to_le_bytes())
    }
}
