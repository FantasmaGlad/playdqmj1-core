use crate::error::{FormatError, check_magic, read_u16_le, read_u32_le};
use crate::staging::camera::point;

pub const LIGHTING_MAGIC: [u8; 4] = *b"SCN\0";
pub const LIGHTING_LEN: usize = 136;
pub const LIGHT_COUNT: usize = 4;
pub const EDGE_COLORS: usize = 8;
pub const FOG_DENSITIES: usize = 32;

const TABLE: &str = "lighting";
const ONE_FX16: i64 = 4_096;
const MAX_CHANNEL: usize = 31;
const MAX_DENSITY: usize = 127;
const MAX_FOG_SLOPE: usize = 15;
const MAX_FOG_OFFSET: usize = 0x7FFF;
const MAX_COLOR: usize = 0x7FFF;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Light {
    pub direction_fx16: [i16; 3],
    pub color: [u8; 3],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fog {
    pub color: [u8; 3],
    pub alpha: u8,
    pub alpha_only: bool,
    pub offset: u32,
    pub slope: u32,
    pub densities: [u8; FOG_DENSITIES],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EdgeMarking {
    Unchanged,
    Off,
    Colors([u16; EDGE_COLORS]),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lighting {
    pub lights: [Option<Light>; LIGHT_COUNT],
    pub fog: Option<Fog>,
    pub edges: EdgeMarking,
}

impl Lighting {
    pub fn parse(data: &[u8]) -> Result<Self, FormatError> {
        check_magic(data, LIGHTING_MAGIC)?;
        let bytes: &[u8; LIGHTING_LEN] =
            data.try_into().map_err(|_| FormatError::InvalidLength {
                table: TABLE,
                expected: LIGHTING_LEN,
                actual: data.len(),
            })?;
        let mut lights = [None; LIGHT_COUNT];
        for (record, light) in lights.iter_mut().enumerate() {
            *light = parse_light(bytes, record)?;
        }
        Ok(Self {
            lights,
            fog: parse_fog(bytes)?,
            edges: parse_edges(bytes)?,
        })
    }
}

fn check(
    record: usize,
    field: &'static str,
    values: impl IntoIterator<Item = usize>,
    max: usize,
) -> Result<(), FormatError> {
    match values.into_iter().find(|&value| value > max) {
        None => Ok(()),
        Some(value) => Err(FormatError::InvalidField {
            table: TABLE,
            record,
            field,
            value,
            max,
        }),
    }
}

fn parse_light(bytes: &[u8; LIGHTING_LEN], record: usize) -> Result<Option<Light>, FormatError> {
    let raw = &bytes[4..].as_chunks::<16>().0[record];
    let [direction @ .., red, green, blue, enabled] = raw;
    if *enabled == 0 {
        return Ok(None);
    }
    let color = [*red, *green, *blue];
    check(record, "light color", color.map(usize::from), MAX_CHANNEL)?;
    let mut axes = [0; 3];
    for (axis, value) in axes.iter_mut().zip(point(direction)) {
        *axis = i16::try_from(value).map_err(|_| FormatError::InvalidField {
            table: TABLE,
            record,
            field: "light direction",
            value: value.unsigned_abs() as usize,
            max: usize::from(i16::MAX.unsigned_abs()),
        })?;
    }
    Ok(Some(Light {
        direction_fx16: normalized(axes),
        color,
    }))
}

fn normalized(axes: [i16; 3]) -> [i16; 3] {
    let square: i64 = axes.iter().map(|&axis| i64::from(axis).pow(2)).sum();
    if square == 0 {
        return axes;
    }
    let scale = ((1 << 56) / square) * (square << 2).isqrt();
    axes.map(|axis| {
        let rounded = (i64::from(axis) * scale + (1 << 44)) >> 45;
        let [low, high, ..] = rounded.clamp(-ONE_FX16, ONE_FX16 - 1).to_le_bytes();
        i16::from_le_bytes([low, high])
    })
}

fn parse_fog(bytes: &[u8; LIGHTING_LEN]) -> Result<Option<Fog>, FormatError> {
    if bytes[0x51] == 0 {
        return Ok(None);
    }
    let [red, green, blue, alpha] = bytes[0x44..].as_chunks().0[0];
    let offset = read_u32_le(bytes, 0x48)?;
    let slope = read_u32_le(bytes, 0x4C)?;
    let mut densities = [0; FOG_DENSITIES];
    densities.copy_from_slice(&bytes[0x54..0x74]);
    let channels = [red, green, blue, alpha].map(usize::from);
    check(0, "fog color", channels, MAX_CHANNEL)?;
    check(0, "fog offset", [offset as usize], MAX_FOG_OFFSET)?;
    check(0, "fog slope", [slope as usize], MAX_FOG_SLOPE)?;
    check(0, "fog mode", [usize::from(bytes[0x50])], 1)?;
    check(0, "fog density", densities.map(usize::from), MAX_DENSITY)?;
    Ok(Some(Fog {
        color: [red, green, blue],
        alpha,
        alpha_only: bytes[0x50] == 1,
        offset,
        slope,
        densities,
    }))
}

fn parse_edges(bytes: &[u8; LIGHTING_LEN]) -> Result<EdgeMarking, FormatError> {
    if bytes[0x85] == 0 {
        return Ok(EdgeMarking::Unchanged);
    }
    if bytes[0x84] == 0 {
        return Ok(EdgeMarking::Off);
    }
    let mut colors = [0; EDGE_COLORS];
    for (rank, color) in colors.iter_mut().enumerate() {
        *color = read_u16_le(bytes, 0x74 + rank * 2)?;
    }
    check(0, "edge color", colors.map(usize::from), MAX_COLOR)?;
    Ok(EdgeMarking::Colors(colors))
}
