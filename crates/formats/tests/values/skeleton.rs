use playdqmj1_formats::g3d::model::{ModelInfo, NODE_DICT_OFFSET, Node};
use playdqmj1_formats::g3d::name::ResourceName;

use crate::Fault;
use crate::blocks::{dictionary, dictionary_len};

const IDENTITY: [i16; 9] = [4096, 0, 0, 0, 4096, 0, 0, 0, 4096];
const UNIT_SCALE: [i32; 3] = [4096; 3];

const NO_TRANSLATION: u16 = 1;
const NO_ROTATION: u16 = 1 << 1;
const NO_SCALE: u16 = 1 << 2;
const PIVOT: u16 = 1 << 3;

struct Stored {
    name: &'static str,
    flags: u16,
    first: i16,
    translation: &'static [i32],
    rotation: &'static [i16],
    scale: &'static [i32],
}

const STORED: [Stored; 6] = [
    Stored {
        name: "root",
        flags: 0,
        first: 1,
        translation: &[4096, -8192, 77],
        rotation: &[2, 3, 4, 5, 6, 7, 8, 9],
        scale: &[2048, 8192, -4096],
    },
    Stored {
        name: "still",
        flags: NO_TRANSLATION | NO_ROTATION | NO_SCALE,
        first: 0,
        translation: &[],
        rotation: &[],
        scale: &[],
    },
    Stored {
        name: "moved",
        flags: NO_ROTATION,
        first: 0,
        translation: &[-1, 2, -3],
        rotation: &[],
        scale: &[5, -6, 7],
    },
    Stored {
        name: "scaled",
        flags: NO_TRANSLATION | NO_ROTATION,
        first: 0,
        translation: &[],
        rotation: &[],
        scale: &[11, 12, 13],
    },
    Stored {
        name: "turned",
        flags: NO_TRANSLATION | NO_SCALE | PIVOT | 1 << 4 | 1 << 8 | 1 << 10,
        first: 0,
        translation: &[],
        rotation: &[100, 200],
        scale: &[],
    },
    Stored {
        name: "tilted",
        flags: NO_SCALE | PIVOT | 6 << 4 | 1 << 9,
        first: 0,
        translation: &[21, 22, 23],
        rotation: &[100, 200],
        scale: &[],
    },
];

fn expected_nodes() -> [Node<'static>; 6] {
    let node = |name: &'static str, translation, rotation, scale| Node {
        name: ResourceName::from_padded(name.as_bytes()),
        translation,
        rotation,
        scale,
    };
    [
        node(
            "root",
            [4096, -8192, 77],
            [1, 4, 7, 2, 5, 8, 3, 6, 9],
            [2048, 8192, -4096],
        ),
        node("still", [0; 3], IDENTITY, UNIT_SCALE),
        node("moved", [-1, 2, -3], IDENTITY, [5, -6, 7]),
        node("scaled", [0; 3], IDENTITY, [11, 12, 13]),
        node(
            "turned",
            [0; 3],
            [0, 100, 200, -4096, 0, 0, 0, 200, -100],
            UNIT_SCALE,
        ),
        node(
            "tilted",
            [21, 22, 23],
            [0, 0, 4096, 100, -200, 0, 200, 100, 0],
            UNIT_SCALE,
        ),
    ]
}

fn stored_model() -> Result<Vec<u8>, Fault> {
    let mut records = Vec::new();
    let mut entries = Vec::new();
    for node in STORED {
        entries.push((node.name, dictionary_len(STORED.len()) + records.len()));
        records.extend(node.flags.to_le_bytes());
        records.extend(node.first.to_le_bytes());
        records.extend(
            node.translation
                .iter()
                .flat_map(|value| value.to_le_bytes()),
        );
        records.extend(node.rotation.iter().flat_map(|value| value.to_le_bytes()));
        records.extend(node.scale.iter().flat_map(|value| value.to_le_bytes()));
    }
    let mut raw = vec![0; NODE_DICT_OFFSET];
    raw.extend(dictionary(&entries)?);
    raw.extend(records);
    Ok(raw)
}

#[test]
fn nodes_read_their_translation_rotation_and_scale() -> Result<(), Fault> {
    let raw = stored_model()?;
    let model = ModelInfo {
        name: ResourceName::from_padded(b"hero"),
        block_size: u32::try_from(raw.len())?,
        node_count: 6,
        material_count: 0,
        polygon_count: 0,
        raw: &raw,
    };
    assert_eq!(model.nodes()?, expected_nodes());
    Ok(())
}
