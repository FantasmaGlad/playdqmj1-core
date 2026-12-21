use crate::error::FormatError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Primitive {
    Triangles,
    Quads,
    TriangleStrip,
    QuadStrip,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GxCommand<'a> {
    Color { r: u8, g: u8, b: u8 },
    Normal { x: i16, y: i16, z: i16 },
    TexCoord { s: i16, t: i16 },
    Vertex { x: i16, y: i16, z: i16 },
    VertexXy { x: i16, y: i16 },
    VertexXz { x: i16, z: i16 },
    VertexYz { y: i16, z: i16 },
    VertexDiff { x: i16, y: i16, z: i16 },
    Begin(Primitive),
    End,
    Other { opcode: u8, params: &'a [u8] },
}

pub const fn param_words(opcode: u8) -> Option<usize> {
    match opcode {
        0x00 | 0x11 | 0x15 | 0x41 => Some(0),
        0x10
        | 0x12..=0x14
        | 0x20..=0x22
        | 0x24..=0x2B
        | 0x30..=0x33
        | 0x40
        | 0x50
        | 0x60
        | 0x72 => Some(1),
        0x23 | 0x71 => Some(2),
        0x1B | 0x1C | 0x70 => Some(3),
        0x1A => Some(9),
        0x17 | 0x19 => Some(12),
        0x16 | 0x18 => Some(16),
        0x34 => Some(32),
        _ => None,
    }
}

#[derive(Debug, Clone)]
pub struct GxStream<'a> {
    bytes: &'a [u8],
    cursor: usize,
    opcodes: [u8; 4],
    next_opcode: usize,
    done: bool,
}

impl<'a> GxStream<'a> {
    pub const fn new(bytes: &'a [u8]) -> Self {
        Self {
            bytes,
            cursor: 0,
            opcodes: [0; 4],
            next_opcode: 4,
            done: false,
        }
    }

    fn next_opcode(&mut self) -> Result<Option<u8>, FormatError> {
        if self.next_opcode == 4 {
            let tail = &self.bytes[self.cursor..];
            if tail.is_empty() {
                return Ok(None);
            }
            self.opcodes = *tail.first_chunk().ok_or(FormatError::Truncated {
                expected: self.cursor + 4,
                actual: self.bytes.len(),
            })?;
            self.cursor += 4;
            self.next_opcode = 0;
        }
        let opcode = self.opcodes[self.next_opcode];
        self.next_opcode += 1;
        Ok(Some(opcode))
    }

    fn read_command(&mut self, opcode: u8) -> Result<GxCommand<'a>, FormatError> {
        let words = param_words(opcode).ok_or(FormatError::UnknownRecord {
            table: "GX",
            kind: u32::from(opcode),
        })?;
        let end = self.cursor + words * 4;
        let params = self
            .bytes
            .get(self.cursor..end)
            .ok_or(FormatError::Truncated {
                expected: end,
                actual: self.bytes.len(),
            })?;
        self.cursor = end;
        Ok(decode(opcode, params))
    }
}

impl<'a> Iterator for GxStream<'a> {
    type Item = Result<GxCommand<'a>, FormatError>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.done {
            return None;
        }
        let command = loop {
            match self.next_opcode() {
                Ok(Some(0x00)) => {}
                Ok(Some(opcode)) => break Some(self.read_command(opcode)),
                Ok(None) => break None,
                Err(err) => break Some(Err(err)),
            }
        };
        self.done = !matches!(command, Some(Ok(_)));
        command
    }
}

impl core::iter::FusedIterator for GxStream<'_> {}

fn decode(opcode: u8, params: &[u8]) -> GxCommand<'_> {
    let w = word(params, 0);
    match opcode {
        0x20 => GxCommand::Color {
            r: five_bits(w),
            g: five_bits(w >> 5),
            b: five_bits(w >> 10),
        },
        0x21 => {
            let [x, y, z] = tenbit_triplet(w);
            GxCommand::Normal { x, y, z }
        }
        0x22 => GxCommand::TexCoord {
            s: low_half(w),
            t: high_half(w),
        },
        0x23 => GxCommand::Vertex {
            x: low_half(w),
            y: high_half(w),
            z: low_half(word(params, 1)),
        },
        0x24 => {
            let [x, y, z] = tenbit_triplet(w).map(|v| v << 6);
            GxCommand::Vertex { x, y, z }
        }
        0x25 => GxCommand::VertexXy {
            x: low_half(w),
            y: high_half(w),
        },
        0x26 => GxCommand::VertexXz {
            x: low_half(w),
            z: high_half(w),
        },
        0x27 => GxCommand::VertexYz {
            y: low_half(w),
            z: high_half(w),
        },
        0x28 => {
            let [x, y, z] = tenbit_triplet(w);
            GxCommand::VertexDiff { x, y, z }
        }
        0x40 => GxCommand::Begin(primitive(w)),
        0x41 => GxCommand::End,
        _ => GxCommand::Other { opcode, params },
    }
}

const fn primitive(w: u32) -> Primitive {
    match w & 3 {
        0 => Primitive::Triangles,
        1 => Primitive::Quads,
        2 => Primitive::TriangleStrip,
        _ => Primitive::QuadStrip,
    }
}

fn word(params: &[u8], index: usize) -> u32 {
    params
        .get(index * 4..index * 4 + 4)
        .map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

const fn five_bits(w: u32) -> u8 {
    w.to_le_bytes()[0] & 0x1F
}

const fn low_half(w: u32) -> i16 {
    let b = w.to_le_bytes();
    i16::from_le_bytes([b[0], b[1]])
}

const fn high_half(w: u32) -> i16 {
    let b = w.to_le_bytes();
    i16::from_le_bytes([b[2], b[3]])
}

const fn sign_extend_10(v: u32) -> i16 {
    low_half((v & 0x3FF) << 6) >> 6
}

const fn tenbit_triplet(w: u32) -> [i16; 3] {
    [
        sign_extend_10(w),
        sign_extend_10(w >> 10),
        sign_extend_10(w >> 20),
    ]
}
