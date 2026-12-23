use crate::error::{FormatError, check_magic, read_u16_le, read_u32_le};
use crate::staging::camera::point;

pub const LIGHTING_MAGIC: [u8; 4] = *b"SCN\0";
pub const LIGHTING_LEN: usize = 136;
pub const LIGHT_COUNT: usize = 4;
pub const EDGE_COLORS: usize = 8;
pub const FOG_DENSITIES: usize = 32;

const TABLE: &str = "lighting";
const ONE_FX32: usize = 4_096;
const MAX_CHANNEL: usize = 31;
const MAX_DENSITY: usize = 127;
const MAX_FOG_SLOPE: usize = 10;
const MAX_FOG_OFFSET: usize = 0x7FFF;
const MAX_COLOR: usize = 0x7FFF;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Light {
    pub direction_fx32: [i32; 3],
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
pub struct Lighting {
    pub lights: [Option<Light>; LIGHT_COUNT],
    pub fog: Option<Fog>,
    pub edge_colors: Option<[u16; EDGE_COLORS]>,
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
            edge_colors: parse_edge_colors(bytes)?,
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
    let light = Light {
        direction_fx32: point(direction),
        color: [*red, *green, *blue],
    };
    let lengths = light
        .direction_fx32
        .map(|axis| axis.unsigned_abs() as usize);
    check(record, "light direction", lengths, ONE_FX32)?;
    check(
        record,
        "light color",
        light.color.map(usize::from),
        MAX_CHANNEL,
    )?;
    Ok(Some(light))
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

fn parse_edge_colors(
    bytes: &[u8; LIGHTING_LEN],
) -> Result<Option<[u16; EDGE_COLORS]>, FormatError> {
    if bytes[0x84] == 0 || bytes[0x85] == 0 {
        return Ok(None);
    }
    let mut colors = [0; EDGE_COLORS];
    for (rank, color) in colors.iter_mut().enumerate() {
        *color = read_u16_le(bytes, 0x74 + rank * 2)?;
    }
    check(0, "edge color", colors.map(usize::from), MAX_COLOR)?;
    Ok(Some(colors))
}
