use playdqmj1_formats::decode_string;
use playdqmj1_formats::tables::encounter::EncounterTable;
use playdqmj1_formats::tables::skill::{TOKUGI_RECORD_SIZE, TokugiTable};

use crate::Fault;

#[test]
fn encounters_keep_their_map_group_and_parameter() -> Result<(), Fault> {
    let mut table = b"ENCT\x02\0\0\0".to_vec();
    table.extend(b"bf001\0\0\0\x34\x12\x78\x56\x01\x02\x03\x04");
    table.extend(b"bf002ab9\x09\0\x0A\0\0\0\0\0");
    let encounters = EncounterTable::parse(&table)?;
    let read: Vec<_> = (0..encounters.len())
        .filter_map(|index| encounters.get(index))
        .map(|entry| (entry.map_tag().to_owned(), entry.group_id(), entry.param()))
        .collect();
    assert_eq!(
        read,
        [
            ("bf001".to_owned(), 0x1234, 0x5678),
            ("bf002ab9".to_owned(), 9, 10),
        ]
    );
    Ok(())
}

#[test]
fn text_commands_show_their_argument_on_two_digits() {
    assert_eq!(decode_string(&[0xD0, 0x01, 0xD0, 0x4C]), "{d0:01}{d0:4c}");
    assert_eq!(decode_string(&[0xD0]), "");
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
