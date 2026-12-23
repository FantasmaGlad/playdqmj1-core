use crate::error::{FormatError, read_u16_le};

pub const LOOK_POSTURES: usize = 11;
pub const LOOK_RECORD_SIZE: usize = 26;
pub const HAND_OVER_POSTURES: usize = 3;

const MASTER_LOOKS: usize = 1;
const SPECIES_LOOKS: usize = 37;
const HAND_OVER_RECORD_SIZE: usize = HAND_OVER_POSTURES * 4;
const AT_END: i32 = -4096;

fn check_stride(table: &'static str, data: &[u8], stride: usize) -> Result<(), FormatError> {
    if data.is_empty() || !data.len().is_multiple_of(stride) {
        return Err(FormatError::InvalidAlignment {
            table,
            size: data.len(),
            stride,
        });
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NameList<'a, const WIDTH: usize> {
    names: &'a [[u8; WIDTH]],
}

impl<'a, const WIDTH: usize> NameList<'a, WIDTH> {
    pub fn parse(table: &'static str, data: &'a [u8]) -> Result<Self, FormatError> {
        check_stride(table, data, WIDTH)?;
        let list = Self {
            names: data.as_chunks().0,
        };
        match (0..list.len()).find(|&record| list.get(record).is_none()) {
            Some(record) => Err(FormatError::InvalidName { table, record }),
            None => Ok(list),
        }
    }

    pub fn len(&self) -> usize {
        self.names.len()
    }

    pub fn is_empty(&self) -> bool {
        self.names.is_empty()
    }

    pub fn get(&self, index: usize) -> Option<&'a str> {
        let name = self.names.get(index)?.split(|&byte| byte == 0).next()?;
        core::str::from_utf8(name)
            .ok()
            .filter(|name| name.is_ascii())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Look<'a> {
    pub kind: u16,
    pub model: &'a str,
    pub postures: [Option<&'a str>; LOOK_POSTURES],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandOver {
    AtFrameFx32(i32),
    AtEnd,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BattleLooks<'a> {
    looks: &'a [[u8; LOOK_RECORD_SIZE]],
    models: NameList<'a, 12>,
    motions: NameList<'a, 16>,
    hand_overs: &'a [[u8; HAND_OVER_RECORD_SIZE]],
}

impl<'a> BattleLooks<'a> {
    pub fn parse(
        looks: &'a [u8],
        models: &'a [u8],
        motions: &'a [u8],
        hand_overs: &'a [u8],
    ) -> Result<Self, FormatError> {
        check_stride("BtlChrTbl", looks, LOOK_RECORD_SIZE)?;
        check_stride("BtlChrTimeTbl", hand_overs, HAND_OVER_RECORD_SIZE)?;
        let parsed = Self {
            looks: looks.as_chunks().0,
            models: NameList::parse("ModelTbl", models)?,
            motions: NameList::parse("MotionTbl", motions)?,
            hand_overs: hand_overs.as_chunks().0,
        };
        for (record, look) in parsed.looks.iter().enumerate() {
            parsed.check(record, look)?;
        }
        Ok(parsed)
    }

    pub fn len(&self) -> usize {
        self.looks.len()
    }

    pub fn is_empty(&self) -> bool {
        self.looks.is_empty()
    }

    pub fn hero(&self) -> Option<Look<'a>> {
        self.look(0)
    }

    pub fn master(&self, model: u8) -> Option<Look<'a>> {
        let index = MASTER_LOOKS + usize::from(model);
        self.look(index).filter(|_| index < SPECIES_LOOKS)
    }

    pub fn species(&self, species: u16) -> Option<Look<'a>> {
        self.look(SPECIES_LOOKS + usize::from(species))
    }

    pub fn hand_over(&self, species: u16, posture: usize) -> Option<HandOver> {
        let record = self.hand_overs.get(usize::from(species))?;
        let first = posture.checked_sub(1)?;
        let raw = *record.as_chunks().0.get(first)?;
        Some(match i32::from_le_bytes(raw) {
            AT_END => HandOver::AtEnd,
            frame => HandOver::AtFrameFx32(frame),
        })
    }

    fn look(&self, index: usize) -> Option<Look<'a>> {
        let [kind, model, postures @ ..] = ranks(self.looks.get(index)?);
        let named = |name: &&str| !name.is_empty();
        Some(Look {
            kind,
            model: self.models.get(usize::from(model)).filter(named)?,
            postures: postures.map(|rank| self.motions.get(usize::from(rank)).filter(named)),
        })
    }

    fn check(&self, record: usize, look: &[u8; LOOK_RECORD_SIZE]) -> Result<(), FormatError> {
        let [_, model, postures @ ..] = ranks(look);
        let model = ("model", usize::from(model), self.models.len());
        let postures = postures.map(|rank| ("posture", usize::from(rank), self.motions.len()));
        for (field, value, len) in core::iter::once(model).chain(postures) {
            if value >= len {
                return Err(FormatError::InvalidField {
                    table: "BtlChrTbl",
                    record,
                    field,
                    value,
                    max: len - 1,
                });
            }
        }
        Ok(())
    }
}

fn ranks(look: &[u8; LOOK_RECORD_SIZE]) -> [u16; LOOK_POSTURES + 2] {
    core::array::from_fn(|at| read_u16_le(look, at * 2).unwrap_or(0))
}
