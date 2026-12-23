mod rom;

use playdqmj1_formats::FormatError;
use playdqmj1_formats::staging::{CameraFrame, CameraPath, Fog, Light, Lighting};
use playdqmj1_nds::{FpkArchive, Rom};

type Fault = Box<dyn std::error::Error>;
type Refusal<'a> = (usize, &'a [u8], usize, &'static str, usize, usize);

fn camera(frames: u32, eyes: u32, targets: u32, words: usize) -> Vec<u8> {
    let mut bytes = b"CAN\0".to_vec();
    for word in [frames, eyes, targets] {
        bytes.extend(word.to_le_bytes());
    }
    let words = (0i32..).take(words).map(|word| word * 0x1000 - 0x3000);
    bytes.extend(words.flat_map(i32::to_le_bytes));
    bytes
}

#[test]
fn a_camera_path_gives_an_eye_and_a_target_for_each_frame() -> Result<(), FormatError> {
    let bytes = camera(2, 16, 40, 12);
    let path = CameraPath::parse(&bytes)?;
    assert_eq!((path.len(), path.is_empty()), (2, false));
    let frame = |eye: i32| CameraFrame {
        eye_fx32: [eye, eye + 1, eye + 2].map(|word| word * 0x1000),
        target_fx32: [eye + 6, eye + 7, eye + 8].map(|word| word * 0x1000),
    };
    let read = [0, 1, 2, usize::MAX].map(|index| path.frame(index));
    assert_eq!(read, [Some(frame(-3)), Some(frame(0)), None, None]);
    let swapped = camera(2, 40, 16, 12);
    let first = CameraPath::parse(&swapped)?.frame(0);
    assert_eq!(first.map(|frame| frame.eye_fx32), Some(frame(3).eye_fx32));
    Ok(())
}

#[test]
fn a_camera_path_stays_in_its_file() {
    let refused = |bytes: &[u8]| CameraPath::parse(bytes).err();
    let outside = |offset, size| {
        Some(FormatError::InvalidBlock {
            format: "camera path",
            offset,
            size,
        })
    };
    assert_eq!(refused(&camera(2, 15, 40, 12)), outside(15, 24));
    assert_eq!(refused(&camera(2, 16, 41, 12)), outside(41, 24));
    assert_eq!(refused(&camera(2, 41, 16, 12)), outside(41, 24));
    let huge = u32::MAX as usize;
    let size = huge.saturating_mul(12);
    assert_eq!(refused(&camera(u32::MAX, 16, 40, 12)), outside(16, size));
    assert_eq!(refused(&camera(1, u32::MAX, 16, 12)), outside(huge, 12));
    assert_eq!(
        refused(&camera(0, 16, 16, 12)),
        Some(FormatError::InvalidRecordCount {
            table: "camera path",
            declared: 0,
            actual: 2,
        })
    );
    assert!(matches!(
        refused(b"CAN\0\x01\0\0"),
        Some(FormatError::Truncated { .. })
    ));
    assert!(matches!(
        refused(b"SCN\0"),
        Some(FormatError::InvalidMagic { .. })
    ));
}

fn scene() -> [u8; 136] {
    let mut bytes = [0; 136];
    bytes[..4].copy_from_slice(b"SCN\0");
    for light in 0..4u8 {
        let start = 4 + usize::from(light) * 16;
        for (axis, value) in [4_096, -4_096, i32::from(light)].into_iter().enumerate() {
            bytes[start + axis * 4..][..4].copy_from_slice(&value.to_le_bytes());
        }
        bytes[start + 12..start + 16].copy_from_slice(&[light, 30, 31, u8::from(light != 2)]);
    }
    bytes[0x44..0x48].copy_from_slice(&[1, 2, 3, 31]);
    bytes[0x48..0x4C].copy_from_slice(&0x7FFFu32.to_le_bytes());
    bytes[0x4C..0x50].copy_from_slice(&10u32.to_le_bytes());
    bytes[0x50..0x52].copy_from_slice(&[1, 1]);
    for (density, value) in bytes[0x54..0x74].iter_mut().zip(96..) {
        *density = value;
    }
    for (rank, color) in (0u16..8).enumerate() {
        bytes[0x74 + rank * 2..][..2].copy_from_slice(&(0x7FF8 + color).to_le_bytes());
    }
    bytes[0x84..0x86].fill(1);
    bytes
}

#[test]
fn a_scene_gives_its_lights_its_fog_and_its_edges() -> Result<(), FormatError> {
    let lighting = Lighting::parse(&scene())?;
    let light = |blue| {
        Some(Light {
            direction_fx32: [4_096, -4_096, i32::from(blue)],
            color: [blue, 30, 31],
        })
    };
    assert_eq!(lighting.lights, [light(0), light(1), None, light(3)]);
    let fog = Fog {
        color: [1, 2, 3],
        alpha: 31,
        alpha_only: true,
        offset: 0x7FFF,
        slope: 10,
        densities: std::array::from_fn(|at| 96 + u8::try_from(at).unwrap_or(0)),
    };
    assert_eq!(lighting.fog, Some(fog));
    let edges = std::array::from_fn(|at| 0x7FF8 + u16::try_from(at).unwrap_or(0));
    assert_eq!(lighting.edge_colors, Some(edges));
    for (at, missing) in [(0x51, "fog"), (0x84, "edges"), (0x85, "edges")] {
        let mut bytes = scene();
        bytes[at] = 0;
        let lighting = Lighting::parse(&bytes)?;
        assert_eq!(lighting.fog.is_none(), missing == "fog", "{at:#x}");
        assert_eq!(
            lighting.edge_colors.is_none(),
            missing == "edges",
            "{at:#x}"
        );
    }
    let mut colored = scene();
    colored[0x50] = 0;
    let fog = Lighting::parse(&colored)?.fog;
    assert_eq!(fog.map(|fog| fog.alpha_only), Some(false));
    Ok(())
}

#[test]
fn a_scene_value_the_console_cannot_take_is_refused() {
    let word = |value: i32| value.to_le_bytes();
    let cases: [Refusal<'_>; 11] = [
        (4, &word(4_097), 0, "light direction", 4_097, 4_096),
        (
            4 + 3 * 16 + 8,
            &word(-4_097),
            3,
            "light direction",
            4_097,
            4_096,
        ),
        (4 + 16 + 12, &[32], 1, "light color", 32, 31),
        (0x44, &[32], 0, "fog color", 32, 31),
        (0x47, &[32], 0, "fog color", 32, 31),
        (0x48, &word(0x8000), 0, "fog offset", 0x8000, 0x7FFF),
        (0x4C, &word(11), 0, "fog slope", 11, 10),
        (0x50, &[2], 0, "fog mode", 2, 1),
        (0x54, &[128], 0, "fog density", 128, 127),
        (0x73, &[128], 0, "fog density", 128, 127),
        (0x83, &[0x80], 0, "edge color", 0x80FF, 0x7FFF),
    ];
    for (at, written, record, field, value, max) in cases {
        let mut bytes = scene();
        bytes[at..at + written.len()].copy_from_slice(written);
        let expected = Err(FormatError::InvalidField {
            table: "lighting",
            record,
            field,
            value,
            max,
        });
        assert_eq!(Lighting::parse(&bytes), expected, "{at:#x}");
    }
    let mut dark = scene();
    dark[4 + 2 * 16 + 12] = 99;
    assert!(Lighting::parse(&dark).is_ok());
    for len in [0, 3, 4, 135] {
        assert!(Lighting::parse(&scene()[..len]).is_err());
    }
    let long = [&scene()[..], &[0]].concat();
    assert!(matches!(
        Lighting::parse(&long),
        Err(FormatError::InvalidLength { actual: 137, .. })
    ));
}

#[test]
#[ignore = "requires a EUR ROM in PLAYDQMJ1_ROM_EUR"]
fn the_cameras_of_the_battle_are_read_whole() -> Result<(), Fault> {
    let bytes = rom::read_eur()?;
    let rom = Rom::parse(&bytes)?;
    let mut lengths = Vec::new();
    for number in 1..=8 {
        let name = format!("ca{number:02}.can");
        let data = rom.nitrofs().file_by_path(&name).ok_or(name)??;
        let path = CameraPath::parse(data)?;
        assert_eq!(data.len(), 16 + path.len() * 24);
        let frames = (0..path.len()).filter_map(|index| path.frame(index));
        let words = frames.flat_map(|frame| [frame.eye_fx32, frame.target_fx32].concat());
        assert!(words.into_iter().all(|word| word.abs() < 62 * 4_096));
        lengths.push(path.len());
    }
    assert_eq!(lengths, [31, 31, 91, 91, 91, 91, 91, 61]);
    Ok(())
}

fn extension(name: &str) -> Option<&str> {
    name.rsplit_once('.').map(|(_, extension)| extension)
}

#[test]
#[ignore = "requires a EUR ROM in PLAYDQMJ1_ROM_EUR"]
fn every_scene_of_the_rom_is_lit() -> Result<(), Fault> {
    let bytes = rom::read_eur()?;
    let rom = Rom::parse(&bytes)?;
    let battle = rom
        .nitrofs()
        .file_by_path("b000h.scn")
        .ok_or("b000h.scn")??;
    let battle = Lighting::parse(battle)?;
    assert_eq!(battle.lights.iter().flatten().count(), 4);
    let (mut scenes, mut edged) = (1, usize::from(battle.edge_colors.is_some()));
    for entry in rom.nitrofs().entries() {
        if extension(&entry.path) != Some("map") {
            continue;
        }
        let archive = rom.nitrofs().file_by_id(entry.file_id.into())?;
        let archive = FpkArchive::parse(archive)?;
        for member in archive
            .entries()
            .iter()
            .filter(|m| extension(m.name) == Some("scn"))
        {
            let lighting = Lighting::parse(member.data)?;
            assert_eq!(lighting.lights.iter().flatten().count(), 4);
            assert!(lighting.fog.is_some());
            scenes += 1;
            edged += usize::from(lighting.edge_colors.is_some());
        }
    }
    assert_eq!((scenes, edged), (165, 149));
    Ok(())
}
