use crate::error::FormatError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlendTerm {
    pub stack: u8,
    pub node: u8,
    pub weight: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenderCommand<'a> {
    Nop,
    End,
    Visibility {
        node: u8,
        visible: bool,
    },
    LoadMatrix {
        stack: u8,
    },
    Material {
        material: u8,
    },
    Shape {
        polygon: u8,
    },
    Node {
        node: u8,
        parent: u8,
        flags: u8,
        store: Option<u8>,
        load: Option<u8>,
    },
    Billboard {
        node: u8,
        y_axis_only: bool,
        store: Option<u8>,
        load: Option<u8>,
    },
    Blend {
        store: u8,
        terms: &'a [u8],
    },
    PosScale {
        inverse: bool,
    },
    EnvironmentMap {
        material: u8,
        flags: u8,
    },
    ProjectionMap {
        material: u8,
        flags: u8,
    },
}

impl RenderCommand<'_> {
    pub fn blend_terms(&self) -> impl Iterator<Item = BlendTerm> + '_ {
        let terms: &[u8] = match self {
            Self::Blend { terms, .. } => terms,
            _ => &[],
        };
        terms.as_chunks::<3>().0.iter().map(|t| BlendTerm {
            stack: t[0],
            node: t[1],
            weight: t[2],
        })
    }
}

#[derive(Debug, Clone)]
pub struct RenderStream<'a> {
    bytes: &'a [u8],
    cursor: usize,
    done: bool,
}

impl<'a> RenderStream<'a> {
    pub const fn new(bytes: &'a [u8]) -> Self {
        Self {
            bytes,
            cursor: 0,
            done: false,
        }
    }

    fn take(&mut self, len: usize) -> Result<&'a [u8], FormatError> {
        let end = self.cursor + len;
        let out = self
            .bytes
            .get(self.cursor..end)
            .ok_or(FormatError::Truncated {
                expected: end,
                actual: self.bytes.len(),
            })?;
        self.cursor = end;
        Ok(out)
    }

    fn read(&mut self) -> Result<RenderCommand<'a>, FormatError> {
        let op = self.take(1)?[0];
        match op & 0x1F {
            0x00 => Ok(RenderCommand::Nop),
            0x01 => Ok(RenderCommand::End),
            0x0B => Ok(RenderCommand::PosScale {
                inverse: op & 0x20 != 0,
            }),
            base @ 0x03..=0x05 => {
                let value = self.take(1)?[0];
                Ok(match base {
                    0x03 => RenderCommand::LoadMatrix { stack: value },
                    0x04 => RenderCommand::Material { material: value },
                    _ => RenderCommand::Shape { polygon: value },
                })
            }
            base @ (0x02 | 0x0C | 0x0D) => {
                let p = self.take(2)?;
                Ok(match base {
                    0x02 => RenderCommand::Visibility {
                        node: p[0],
                        visible: p[1] != 0,
                    },
                    0x0C => RenderCommand::EnvironmentMap {
                        material: p[0],
                        flags: p[1],
                    },
                    _ => RenderCommand::ProjectionMap {
                        material: p[0],
                        flags: p[1],
                    },
                })
            }
            0x06..=0x08 => self.read_node(op),
            0x09 => {
                let head = self.take(2)?;
                let terms = self.take(usize::from(head[1]) * 3)?;
                Ok(RenderCommand::Blend {
                    store: head[0],
                    terms,
                })
            }
            _ => Err(FormatError::UnknownRecord {
                table: "SBC",
                kind: u32::from(op),
            }),
        }
    }

    fn read_node(&mut self, op: u8) -> Result<RenderCommand<'a>, FormatError> {
        let store = op & 0x20 != 0;
        let load = op & 0x40 != 0;
        let extra = usize::from(store) + usize::from(load);
        if op & 0x1F == 0x06 {
            let p = self.take(3 + extra)?;
            let (store, load) = slots(&p[3..], store, load);
            return Ok(RenderCommand::Node {
                node: p[0],
                parent: p[1],
                flags: p[2],
                store,
                load,
            });
        }
        let p = self.take(1 + extra)?;
        let (store, load) = slots(&p[1..], store, load);
        Ok(RenderCommand::Billboard {
            node: p[0],
            y_axis_only: op & 0x1F == 0x08,
            store,
            load,
        })
    }
}

fn slots(tail: &[u8], store: bool, load: bool) -> (Option<u8>, Option<u8>) {
    let store_slot = if store { tail.first().copied() } else { None };
    let load_slot = if load {
        tail.get(usize::from(store)).copied()
    } else {
        None
    };
    (store_slot, load_slot)
}

impl<'a> Iterator for RenderStream<'a> {
    type Item = Result<RenderCommand<'a>, FormatError>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.done || self.cursor >= self.bytes.len() {
            return None;
        }
        let command = self.read();
        self.done = matches!(command, Err(_) | Ok(RenderCommand::End));
        Some(command)
    }
}

impl core::iter::FusedIterator for RenderStream<'_> {}
