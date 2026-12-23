use playdqmj1_formats::tables::encounter::EncounterTable;
use playdqmj1_formats::tables::skill::{TOKUGI_RECORD_SIZE, TokugiTable};
use playdqmj1_formats::{FormatError, decode_string};

use crate::Fault;

#[test]
fn an_encounter_reads_each_field_at_its_offset() -> Result<(), Fault> {
    let mut table = b"ENCT\x02\0\0\0".to_vec();
    table.extend(b"BF001B\0\0\x03\x01\x05\x02\x24\x0C\x09\x77");
    table.extend(b"BD054A__\x04\0\x01\0\x0D\x01\x02\0");
    let encounters = EncounterTable::parse(&table)?;
    let read: Vec<_> = (0..encounters.len())
        .filter_map(|index| encounters.get(index))
        .map(|entry| {
            let place = (
                entry.scenery().to_owned(),
                entry.terrain(),
                entry.is_night(),
            );
            (place, entry.zone(), entry.scheme(), entry.variant())
        })
        .collect();
    assert_eq!(
        read,
        [
            (("BF001B".to_owned(), 3, true), 0x0205, 0x0C24, 9),
            (("BD054A__".to_owned(), 4, false), 1, 0x010D, 2),
        ]
    );
    Ok(())
}

#[test]
fn an_encounter_without_a_scenery_name_is_refused() -> Result<(), Fault> {
    let table = |name: &[u8; 8]| {
        let mut table = b"ENCT\x02\0\0\0BF001B\0\0\x03\x01\x05\x02\x24\x0C\x09\x77".to_vec();
        table.extend(name);
        table.extend([0; 8]);
        table
    };
    let refused = Some(FormatError::InvalidName {
        table: "ENCT",
        record: 1,
    });
    for name in [
        b"\0F001A\0\0",
        b"BF\xE9 1A\0\0",
        b"BF\xC3\xA91A\0\0",
        b"BF 01A\0\0",
        b"BF\x7F01A\0\0",
    ] {
        assert_eq!(
            EncounterTable::parse(&table(name)).err(),
            refused,
            "{name:?}"
        );
    }
    let trailing = table(b"BF001A\0\xE9");
    let kept = EncounterTable::parse(&trailing)?.get(1);
    assert_eq!(kept.map(|entry| entry.scenery()), Some("BF001A"));
    Ok(())
}

#[test]
fn text_commands_show_their_argument_on_two_digits() {
    assert_eq!(decode_string(&[0xD0, 0x01, 0xD0, 0x4C]), "{d0:01}{d0:4c}");
}

#[test]
fn a_skill_reads_each_field_at_its_offset() -> Result<(), Fault> {
    let mut table = vec![0; TOKUGI_RECORD_SIZE];
    table.extend((0..40u8).map(|at| if at % 2 == 0 { at } else { 0x80 | at }));
    let table = TokugiTable::parse(&table)?;
    let skill = table.get(1).ok_or("second skill")?;
    let signed = |low: u8| i16::from_le_bytes([low, 0x80 | (low + 1)]);
    assert_eq!(skill.category(), 0);
    assert_eq!(skill.signed_mp_cost(), signed(2));
    assert_eq!(skill.target_side(), 0x85);
    assert_eq!(skill.target_spread(), 6);
    assert_eq!(skill.solo_enemy_min_power(), signed(8));
    assert_eq!(skill.solo_enemy_max_power(), signed(10));
    assert_eq!(skill.player_min_power(), signed(12));
    assert_eq!(skill.player_max_power(), signed(14));
    assert_eq!(skill.min_wisdom(), signed(16));
    assert_eq!(skill.max_wisdom(), signed(18));
    assert_eq!(skill.variance(), signed(20));
    assert_eq!(skill.element(), 22);
    assert_eq!(skill.resist_category_primary(), 0x97);
    assert_eq!(skill.resist_category_secondary(), 24);
    assert_eq!(skill.ai_restrictions(), 0x99);
    assert_eq!(skill.flags(), 0x9F1E_9D1C);
    assert_eq!(skill.damage_cap(), 0xA120);
    assert_eq!(skill.tension_flags(), 0xA322);
    assert_eq!(skill.weapon_flags(), 0xA726);
    Ok(())
}
