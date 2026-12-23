mod rom;

use playdqmj1_formats::FormatError;
use playdqmj1_formats::staging::{CameraFrame, CameraPath, EdgeMarking, Fog, Light, Lighting};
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
    assert_eq!(refused(&camera(2, 16, 44, 12)), outside(44, 24));
    assert_eq!(refused(&camera(2, 44, 16, 12)), outside(44, 24));
    for shifted in 17..20 {
        assert_eq!(
            refused(&camera(1, shifted, 16, 12)),
            outside(shifted as usize, 12)
        );
        assert_eq!(
            refused(&camera(1, 16, shifted, 12)),
            outside(shifted as usize, 12)
        );
    }
    let huge = u32::MAX as usize;
    let size = huge.saturating_mul(12);
    assert_eq!(refused(&camera(u32::MAX, 16, 40, 12)), outside(16, size));
    assert_eq!(
        refused(&camera(1, u32::MAX - 3, 16, 12)),
        outside(huge - 3, 12)
    );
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
        bytes[start + 12..start + 16].copy_from_slice(&[
            light,
            30,
            31,
            if light == 2 { 0 } else { light + 1 },
        ]);
    }
    bytes[0x44..0x48].copy_from_slice(&[1, 2, 3, 31]);
    bytes[0x48..0x4C].copy_from_slice(&0x7FFFu32.to_le_bytes());
    bytes[0x4C..0x50].copy_from_slice(&15u32.to_le_bytes());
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
    let light = |red, depth| {
        Some(Light {
            direction_fx16: [2_896, -2_896, depth],
            color: [red, 30, 31],
        })
    };
    assert_eq!(
        lighting.lights,
        [light(0, 0), light(1, 1), None, light(3, 2)]
    );
    let fog = Fog {
        color: [1, 2, 3],
        alpha: 31,
        alpha_only: true,
        offset: 0x7FFF,
        slope: 15,
        densities: std::array::from_fn(|at| 96 + u8::try_from(at).unwrap_or(0)),
    };
    assert_eq!(lighting.fog, Some(fog));
    let edges = std::array::from_fn(|at| 0x7FF8 + u16::try_from(at).unwrap_or(0));
    assert_eq!(lighting.edges, EdgeMarking::Colors(edges));
    let changed = |at: usize, value| {
        let mut bytes = scene();
        bytes[at] = value;
        Lighting::parse(&bytes)
    };
    assert_eq!(changed(0x51, 0)?.fog, None);
    assert_eq!(changed(0x51, 2)?, lighting);
    assert_eq!(changed(0x84, 0)?.edges, EdgeMarking::Off);
    assert_eq!(changed(0x85, 0)?.edges, EdgeMarking::Unchanged);
    assert_eq!(changed(0x84, 2)?, lighting);
    assert_eq!(changed(0x85, 2)?, lighting);
    let mut colored = scene();
    colored[0x50] = 0;
    let fog = Lighting::parse(&colored)?.fog;
    assert_eq!(fog.map(|fog| fog.alpha_only), Some(false));
    Ok(())
}

#[test]
fn a_scene_value_the_console_cannot_take_is_refused() {
    let word = |value: i32| value.to_le_bytes();
    let cases: [Refusal<'_>; 15] = [
        (4, &word(0x8000), 0, "light direction", 0x8000, 0x7FFF),
        (0x3C, &word(-0x8001), 3, "light direction", 0x8001, 0x7FFF),
        (0x20, &[32], 1, "light color", 32, 31),
        (0x21, &[32], 1, "light color", 32, 31),
        (0x22, &[32], 1, "light color", 32, 31),
        (0x44, &[32], 0, "fog color", 32, 31),
        (0x45, &[32], 0, "fog color", 32, 31),
        (0x46, &[32], 0, "fog color", 32, 31),
        (0x47, &[32], 0, "fog color", 32, 31),
        (0x48, &word(0x8000), 0, "fog offset", 0x8000, 0x7FFF),
        (0x4C, &word(16), 0, "fog slope", 16, 15),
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
    for (switch, unread) in [(0x33, 0x30), (0x51, 0x44), (0x84, 0x83), (0x85, 0x83)] {
        let mut dark = scene();
        dark[switch] = 0;
        dark[unread] = u8::MAX;
        assert!(Lighting::parse(&dark).is_ok(), "{switch:#x}");
    }
    for len in [0, 3, 4, 135] {
        assert!(Lighting::parse(&scene()[..len]).is_err());
    }
    let long = [&scene()[..], &[0]].concat();
    assert!(matches!(
        Lighting::parse(&long),
        Err(FormatError::InvalidLength { actual: 137, .. })
    ));
}

fn digest(directions: impl IntoIterator<Item = [i16; 3]>) -> u64 {
    let bytes = directions.into_iter().flatten().flat_map(i16::to_le_bytes);
    bytes.fold(0xcbf2_9ce4_8422_2325, |digest, byte| {
        (digest ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

fn direction(axes: [i16; 3]) -> Result<[i16; 3], Fault> {
    let mut bytes = scene();
    for (axis, value) in axes.into_iter().enumerate() {
        bytes[4 + axis * 4..][..4].copy_from_slice(&i32::from(value).to_le_bytes());
    }
    let [light, ..] = Lighting::parse(&bytes)?.lights;
    Ok(light.ok_or("light")?.direction_fx16)
}

#[test]
fn a_direction_is_brought_to_the_length_the_game_gives_it() -> Result<(), Fault> {
    for (axes, expected) in [
        ([0, 0, 0], [0, 0, 0]),
        ([4_096, 0, 0], [4_095, 0, 0]),
        ([-4_096, 0, 0], [-4_096, 0, 0]),
        ([0, 4_097, 0], [0, 4_095, 0]),
        ([-1, 1, -1], [-2_048, 2_048, -2_048]),
        ([i16::MIN; 3], [-2_365; 3]),
        ([i16::MAX; 3], [2_365; 3]),
    ] {
        assert_eq!(direction(axes)?, expected, "{axes:?}");
    }
    let mut state = 0x0123_4567u32;
    let mut draw = |shift: u32| {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let [.., low, high] = state.to_le_bytes();
        i16::from_le_bytes([low, high]) >> shift
    };
    let mut directions = Vec::new();
    for rank in 0..4_096 {
        let axes = [draw(rank % 16), draw(rank % 16), draw(rank % 16)];
        directions.push(direction(axes)?);
    }
    assert_eq!(digest(directions), 0x9353_c397_a0fa_b49f);
    Ok(())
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
    let mut scenes = vec![Lighting::parse(battle)?];
    let entries = rom.nitrofs().entries().iter();
    let mut maps: Vec<_> = entries
        .filter(|entry| extension(&entry.path) == Some("map"))
        .collect();
    maps.sort_by_key(|entry| &entry.path);
    for map in maps {
        let archive = rom.nitrofs().file_by_id(map.file_id.into())?;
        let archive = FpkArchive::parse(archive)?;
        let members = archive.entries().iter();
        for member in members.filter(|member| extension(member.name) == Some("scn")) {
            scenes.push(Lighting::parse(member.data)?);
        }
    }
    assert!(scenes.iter().all(|scene| scene.fog.is_some()));
    let off = scenes
        .iter()
        .filter(|scene| scene.edges == EdgeMarking::Off);
    assert_eq!((scenes.len(), off.count()), (165, 16));
    let lights: Vec<_> = scenes
        .iter()
        .flat_map(|scene| scene.lights)
        .flatten()
        .collect();
    assert_eq!(lights.len(), 4 * scenes.len());
    let directions = lights.iter().map(|light| light.direction_fx16);
    assert_eq!(digest(directions), 0x5dcc_401e_74ee_a22f);
    Ok(())
}
