use playdqmj1_formats::FormatError;
use playdqmj1_formats::staging::effect::{
    EFFECT_CUE_SIZE, EFFECT_TABLE_LEN, EffectCue, EffectPhase, EffectTable, WHIP_EFFECT_TABLE_LEN,
    WhipEffectTable,
};
use playdqmj1_formats::staging::scenery::MAX_SCENERY_NAMES;
use playdqmj1_formats::staging::{BattleLooks, CodeImage, HandOver, NameList, Scenery};

const PHASES: [EffectPhase; 9] = [
    EffectPhase::Launch,
    EffectPhase::Blow,
    EffectPhase::CriticalBlow,
    EffectPhase::Aftermath,
    EffectPhase::FirstVariant,
    EffectPhase::SecondVariant,
    EffectPhase::ItemLaunch,
    EffectPhase::ItemOnAlly,
    EffectPhase::ItemOnFoe,
];

#[test]
fn an_effect_is_found_by_phase_side_and_action() -> Result<(), FormatError> {
    let mut table = vec![0; EFFECT_TABLE_LEN];
    let mut whips = vec![0; WHIP_EFFECT_TABLE_LEN];
    for (block, foe) in (0..18).map(|block| (block, block % 2 == 1)) {
        let camera = u8::try_from(block / 2).unwrap_or(0);
        let cue = [u8::from(foe), 13, 234, camera, 0xFF, 7, 0];
        let action = (block * 256 + 200) * EFFECT_CUE_SIZE;
        table[action..action + EFFECT_CUE_SIZE].copy_from_slice(&cue);
        let whip = block * EFFECT_CUE_SIZE;
        whips[whip..whip + EFFECT_CUE_SIZE].copy_from_slice(&cue);
    }
    let effects = EffectTable::parse(&table)?;
    let whip_effects = WhipEffectTable::parse(&whips)?;
    for (camera, phase) in (0u8..).zip(PHASES) {
        for foe in [false, true] {
            let expected = EffectCue {
                posture: u8::from(foe),
                motion: 13,
                effect: 234,
                camera,
                sequence: None,
                stream: Some(7),
            };
            assert_eq!(effects.cue(phase, foe, 200), expected);
            assert_eq!(whip_effects.cue(phase, foe), expected);
            assert_eq!(effects.cue(phase, foe, 201).effect, 0);
        }
    }
    Ok(())
}

#[test]
fn an_effect_beyond_the_functions_of_the_game_is_refused() {
    let limits = [
        (0, "posture", 15),
        (1, "motion", 13),
        (2, "effect", 234),
        (3, "camera", 14),
    ];
    for (at, field, max) in limits {
        let mut whips = vec![0; WHIP_EFFECT_TABLE_LEN];
        whips[5 * EFFECT_CUE_SIZE + at] = max;
        assert!(WhipEffectTable::parse(&whips).is_ok(), "{field}");
        whips[5 * EFFECT_CUE_SIZE + at] += 1;
        assert_eq!(
            WhipEffectTable::parse(&whips),
            Err(FormatError::InvalidField {
                table: "BtlEfcTblWhip",
                record: 5,
                field,
                value: usize::from(max) + 1,
                max: usize::from(max),
            })
        );
    }
    for len in [0, EFFECT_TABLE_LEN - 1, EFFECT_TABLE_LEN + EFFECT_CUE_SIZE] {
        assert!(matches!(
            EffectTable::parse(&vec![0; len]),
            Err(FormatError::InvalidLength { actual, .. }) if actual == len
        ));
    }
}

fn names<const WIDTH: usize>(names: &[&str]) -> Vec<u8> {
    let mut bytes = Vec::new();
    for name in names {
        let mut entry = [0; WIDTH];
        entry[..name.len()].copy_from_slice(name.as_bytes());
        bytes.extend_from_slice(&entry);
    }
    bytes
}

fn look(kind: u16, model: u16, first: u16, second: u16) -> [u8; 26] {
    let mut row = [0; 26];
    for (at, value) in [kind, model, first, second].into_iter().enumerate() {
        row[at * 2..at * 2 + 2].copy_from_slice(&value.to_le_bytes());
    }
    row
}

#[test]
fn a_look_names_its_model_and_its_postures() -> Result<(), FormatError> {
    let mut looks = vec![[0; 26]; 40];
    looks[0] = look(0, 1, 1, 0);
    looks[36] = look(1, 2, 2, 1);
    looks[39] = look(4, 1, 0, 2);
    let looks = looks.as_flattened();
    let models = names::<12>(&["", "hero", "twelve_wide_"]);
    let motions = names::<16>(&["", "hero_00", "hero_01"]);
    let mut times = [0; 36];
    times[24..28].copy_from_slice(&40_960i32.to_le_bytes());
    times[32..36].copy_from_slice(&(-4_096i32).to_le_bytes());
    let table = BattleLooks::parse(looks, &models, &motions, &times)?;
    assert_eq!((table.len(), table.is_empty()), (40, false));
    let hero = table.hero().ok_or(FormatError::Truncated {
        expected: 1,
        actual: 0,
    })?;
    assert_eq!((hero.kind, hero.model), (0, "hero"));
    assert_eq!(hero.postures[..3], [Some("hero_00"), None, None]);
    assert_eq!(
        table.master(35).map(|look| look.model),
        Some("twelve_wide_")
    );
    assert_eq!(table.master(38), None);
    assert_eq!(table.master(0), None);
    let species = table.species(2).map(|look| (look.kind, look.postures[1]));
    assert_eq!(species, Some((4, Some("hero_01"))));
    assert_eq!(table.species(3), None);
    let hand_overs = [0, 1, 2, 3, 4].map(|posture| table.hand_over(2, posture));
    assert_eq!(
        hand_overs,
        [
            None,
            Some(HandOver::AtFrameFx32(40_960)),
            Some(HandOver::AtFrameFx32(0)),
            Some(HandOver::AtEnd),
            None,
        ]
    );
    assert_eq!(table.hand_over(3, 1), None);
    Ok(())
}

#[test]
fn a_look_outside_the_name_lists_is_refused() {
    let models = names::<12>(&["", "hero"]);
    let motions = names::<16>(&["", "hero_00"]);
    let parse = |row: [u8; 26]| {
        let looks = [[0; 26], row];
        BattleLooks::parse(looks.as_flattened(), &models, &motions, &[0; 12]).err()
    };
    let fault = |field, value| {
        Some(FormatError::InvalidField {
            table: "BtlChrTbl",
            record: 1,
            field,
            value,
            max: 1,
        })
    };
    assert_eq!(parse(look(0, 1, 1, 1)), None);
    assert_eq!(parse(look(0, 2, 0, 0)), fault("model", 2));
    assert_eq!(parse(look(0, 0, 0, 0xFFFF)), fault("posture", 0xFFFF));
    let mut spoiled = models.clone();
    spoiled[14] = 0xE9;
    assert_eq!(
        NameList::<12>::parse("ModelTbl", &spoiled),
        Err(FormatError::InvalidName {
            table: "ModelTbl",
            record: 1,
        })
    );
    assert!(matches!(
        NameList::<12>::parse("ModelTbl", &models[1..]),
        Err(FormatError::InvalidAlignment { stride: 12, .. })
    ));
    assert!(matches!(
        BattleLooks::parse(&[0; 26], &models, &motions, &[0; 11]),
        Err(FormatError::InvalidAlignment { stride: 12, .. })
    ));
}

fn code_image() -> Vec<u8> {
    let mut bytes = Vec::new();
    for pointer in [0x1010u32, 0x1018, 0x1010, 0x1020] {
        bytes.extend_from_slice(&pointer.to_le_bytes());
    }
    bytes.extend_from_slice(b"bf001a\0\0bf001b\0\0eight_wi\0");
    bytes
}

#[test]
fn sceneries_are_read_through_the_pointers_of_the_code() -> Result<(), FormatError> {
    let bytes = code_image();
    let image = CodeImage {
        address: 0x1000,
        bytes: &bytes,
    };
    assert_eq!(image.scenery_names(0x1004, 2)?, ["bf001b", "bf001a"]);
    let expected = Scenery {
        day: "bf001a",
        night: "bf001b",
    };
    assert_eq!(image.sceneries(0x1000, 1)?, [expected]);
    assert_eq!(
        image.scenery_names(0x100C, 1),
        Err(FormatError::InvalidName {
            table: "scenery names",
            record: 0,
        })
    );
    let outside = |record, address| FormatError::InvalidPointer {
        table: "scenery names",
        record,
        address,
    };
    assert_eq!(image.scenery_names(0xFFF, 1), Err(outside(0, 0xFFF)));
    assert_eq!(
        image.scenery_names(0x1008, 3),
        Err(FormatError::InvalidName {
            table: "scenery names",
            record: 1,
        })
    );
    let stray = [0, 0x10, 0, 0, 0xFF, 0xFF, 0xFF, 0xFF];
    let image = CodeImage {
        address: 0x1000,
        bytes: &stray,
    };
    assert_eq!(image.scenery_names(0x1004, 1), Err(outside(0, u32::MAX)));
    assert!(matches!(
        image.scenery_names(0x1008, 1),
        Err(FormatError::Truncated { .. })
    ));
    assert!(matches!(
        image.sceneries(0x1000, usize::MAX),
        Err(FormatError::TooManyRecords { .. })
    ));
    Ok(())
}

#[test]
fn a_master_has_one_of_thirty_six_looks() -> Result<(), FormatError> {
    let looks = [look(1, 1, 1, 1); 38];
    let models = names::<12>(&["", "hero"]);
    let motions = names::<16>(&["", "hero_00"]);
    let table = BattleLooks::parse(looks.as_flattened(), &models, &motions, &[0; 12])?;
    assert!(table.species(0).is_some());
    let known = (0..=u8::MAX).filter(|&model| table.master(model).is_some());
    assert_eq!(known.collect::<Vec<_>>(), (0..36).collect::<Vec<_>>());
    Ok(())
}

#[test]
fn a_scenery_name_is_plain_text() {
    for name in ["bf\u{e9}01a", "bf 01a", "bf\u{7f}01a", ""] {
        let mut bytes = 0x1004u32.to_le_bytes().to_vec();
        bytes.extend_from_slice(name.as_bytes());
        bytes.push(0);
        let image = CodeImage {
            address: 0x1000,
            bytes: &bytes,
        };
        assert_eq!(
            image.scenery_names(0x1000, 1),
            Err(FormatError::InvalidName {
                table: "scenery names",
                record: 0,
            }),
            "{name:?}"
        );
    }
}

#[test]
fn a_scenery_list_has_a_bounded_length() {
    let mut bytes = 0x1000u32.to_le_bytes().repeat(MAX_SCENERY_NAMES + 1);
    bytes[..4].copy_from_slice(b"b1\0\0");
    let image = CodeImage {
        address: 0x1000,
        bytes: &bytes,
    };
    let names = image.scenery_names(0x1004, MAX_SCENERY_NAMES);
    assert_eq!(names.map(|names| names.len()), Ok(MAX_SCENERY_NAMES));
    assert_eq!(
        image.scenery_names(0x1004, MAX_SCENERY_NAMES + 1),
        Err(FormatError::TooManyRecords {
            table: "scenery names",
            count: MAX_SCENERY_NAMES + 1,
            max: MAX_SCENERY_NAMES,
        })
    );
}
