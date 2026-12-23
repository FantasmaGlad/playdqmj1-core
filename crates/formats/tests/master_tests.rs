use playdqmj1_formats::FormatError;
use playdqmj1_formats::tables::MAX_TABLE_RECORDS;
use playdqmj1_formats::tables::master::{
    BTL_MSTR_MAGIC, BattleMasterTable, FLD_MSTR_MAGIC, FieldMasterTable, MASTER_ITEM_RULES_LEN,
    MasterItemRules,
};
use playdqmj1_formats::tables::pattern::{Candidate, MSTR_PTN_MAGIC, MasterPatternTable};

const DRAWN: u8 = 0xFF;

fn table<const N: usize>(magic: [u8; 4], rows: &[[u8; N]]) -> Vec<u8> {
    let mut bytes = magic.to_vec();
    bytes.extend_from_slice(&u32::try_from(rows.len()).unwrap_or(u32::MAX).to_le_bytes());
    bytes.extend_from_slice(rows.as_flattened());
    bytes
}

fn pattern(size: u8, imposed: [u8; 3], weights: [u8; 5], repeats: [u8; 5]) -> [u8; 26] {
    let mut row = [0; 26];
    row[0] = size;
    row[1..4].copy_from_slice(&imposed);
    row[4..9].copy_from_slice(&weights);
    row[9..14].copy_from_slice(&repeats);
    row[14..24].copy_from_slice(&[10, 1, 11, 1, 12, 1, 13, 1, 14, 1]);
    row[24..].copy_from_slice(&[0x34, 0x12]);
    row
}

#[test]
fn a_pattern_outside_its_own_table_is_refused() -> Result<(), FormatError> {
    let good = pattern(3, [0, DRAWN, 0x80], [1, 2, 3, 4, 5], [0, 1, 0, 1, 0]);
    let bytes = table(MSTR_PTN_MAGIC, &[good, good]);
    let table_of = MasterPatternTable::parse(&bytes)?;
    assert_eq!((table_of.len(), table_of.is_empty()), (2, false));
    let first = table_of.find(0x1234);
    assert_eq!(first.map(|p| (p.id(), p.size())), Some((0x1234, 3)));
    assert_eq!(first.map(|p| p.raw()), Some(&good[..]));
    assert_eq!(table_of.find(0x1235), None);
    let imposed = first.map(|p| [0, 1, 2, 3].map(|place| p.imposed(place)));
    assert_eq!(imposed, Some([Some(0), None, None, None]));
    let last = Candidate {
        sheet: 0x10E,
        weight: 5,
        repeats: false,
    };
    assert_eq!(first.and_then(|p| p.candidate(4)), Some(last));
    assert_eq!(first.and_then(|p| p.candidate(5)), None);

    let refused = |row| {
        let bytes = table(MSTR_PTN_MAGIC, &[good, row]);
        MasterPatternTable::parse(&bytes).err()
    };
    let fault = |field, value, max| FormatError::InvalidField {
        table: "MstrPtnTbl",
        record: 1,
        field,
        value,
        max,
    };
    let large = pattern(4, [0; 3], [1; 5], [0; 5]);
    assert_eq!(refused(large), Some(fault("size", 4, 3)));
    let beyond = pattern(3, [0, 0, 5], [1; 5], [0; 5]);
    assert_eq!(refused(beyond), Some(fault("imposed rank", 5, 4)));
    Ok(())
}

#[test]
fn master_fields_come_from_their_offsets() -> Result<(), FormatError> {
    let mut row: [u8; 20] = std::array::from_fn(|at| u8::try_from(at).unwrap_or(0));
    let set = table(BTL_MSTR_MAGIC, &[row]);
    let master = BattleMasterTable::parse(&set)?.get(0);
    assert_eq!(master.map(|m| m.model()), Some(0));
    assert_eq!(master.and_then(|m| m.scout_habit()), Some(4));
    assert_eq!(master.and_then(|m| m.item_rule()), Some(5));
    assert_eq!(
        master.map(|m| (m.drop_rate(), m.drop_item())),
        Some((9, 10))
    );
    assert_eq!(master.map(|m| m.gold()), Some(0x0F0E_0D0C));
    assert_eq!(master.map(|m| m.monster_marks()), Some([16, 17, 18]));
    row[4..6].fill(0xFF);
    let unset = table(BTL_MSTR_MAGIC, &[row]);
    let master = BattleMasterTable::parse(&unset)?.get(0);
    assert_eq!(
        master.map(|m| (m.scout_habit(), m.item_rule())),
        Some((None, None))
    );

    let field = table(FLD_MSTR_MAGIC, &[[7, 8, 9, 10]]);
    let master = FieldMasterTable::parse(&field)?.get(0);
    let read = master.map(|m| (m.model(), m.speech_family(), m.pattern_id()));
    assert_eq!(read, Some((7, 8, 0x0A09)));

    let rules: [u8; MASTER_ITEM_RULES_LEN] =
        std::array::from_fn(|at| u8::try_from(at).unwrap_or(0));
    let rules = MasterItemRules::parse(&rules)?;
    assert_eq!(rules.items(0), Some([0, 1]));
    assert_eq!(rules.items(13), Some([26, 27]));
    assert_eq!(rules.items(14), None);
    assert!(matches!(
        MasterItemRules::parse(&[0; 27]),
        Err(FormatError::InvalidLength { actual: 27, .. })
    ));
    Ok(())
}

#[test]
fn a_scheme_is_the_first_of_its_number() -> Result<(), FormatError> {
    let first = pattern(1, [0; 3], [1; 5], [0; 5]);
    let second = pattern(2, [0; 3], [1; 5], [0; 5]);
    let bytes = table(MSTR_PTN_MAGIC, &[first, second]);
    let found = MasterPatternTable::parse(&bytes)?.find(0x1234);
    assert_eq!(found.map(|pattern| pattern.size()), Some(1));
    Ok(())
}

#[test]
fn a_rank_is_checked_at_the_places_a_small_team_leaves_empty() {
    let row = pattern(1, [0, 0, 5], [1; 5], [0; 5]);
    let bytes = table(MSTR_PTN_MAGIC, &[row]);
    let fault = MasterPatternTable::parse(&bytes).err();
    assert_eq!(
        fault.map(|fault| fault.to_string()).as_deref(),
        Some("MstrPtnTbl record 0 has imposed rank 5, above 4")
    );
}

#[test]
fn a_table_is_as_long_as_its_header_says() {
    let mut bytes = table(FLD_MSTR_MAGIC, &[[1, 2, 3, 4]; 2]);
    assert!(FieldMasterTable::parse(&bytes).is_ok());
    let fault = |actual| {
        Err(FormatError::InvalidLength {
            table: "FldMstrPrm",
            expected: 16,
            actual,
        })
    };
    assert_eq!(FieldMasterTable::parse(&bytes[..15]), fault(15));
    bytes.push(0);
    assert_eq!(FieldMasterTable::parse(&bytes), fault(17));
}

#[test]
fn a_table_holds_a_bounded_number_of_records() {
    let full = table(FLD_MSTR_MAGIC, &vec![[0; 4]; MAX_TABLE_RECORDS]);
    let read = FieldMasterTable::parse(&full).map(|table| table.len());
    assert_eq!(read, Ok(MAX_TABLE_RECORDS));
    let crowded = table(FLD_MSTR_MAGIC, &vec![[0; 4]; MAX_TABLE_RECORDS + 1]);
    assert_eq!(
        FieldMasterTable::parse(&crowded),
        Err(FormatError::TooManyRecords {
            table: "FldMstrPrm",
            count: MAX_TABLE_RECORDS + 1,
            max: MAX_TABLE_RECORDS,
        })
    );
}
