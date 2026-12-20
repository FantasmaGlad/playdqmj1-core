use std::path::Path;

#[test]
fn nds_crate_has_zero_dependencies() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).join("../nds/Cargo.toml");
    let content = std::fs::read_to_string(&manifest);
    assert!(content.is_ok());
    if let Ok(text) = content {
        assert!(!text.contains("[dependencies]"));
    }
}
