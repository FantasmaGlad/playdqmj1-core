use std::path::Path;

fn read_manifest(rel: &str) -> String {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).join(rel);
    let content = std::fs::read_to_string(&manifest);
    assert!(content.is_ok());
    content.unwrap_or_default()
}

#[test]
fn nds_crate_has_zero_dependencies() {
    let text = read_manifest("../nds/Cargo.toml");
    assert!(!text.contains("[dependencies]"));
}

#[test]
fn formats_depends_only_on_nds() {
    let text = read_manifest("../formats/Cargo.toml");
    assert!(text.contains("playdqmj1-nds"));
    assert!(!text.contains("playdqmj1-save"));
    assert!(!text.contains("playdqmj1-sim"));
}

#[test]
fn save_depends_only_on_formats() {
    let text = read_manifest("../save/Cargo.toml");
    assert!(text.contains("playdqmj1-formats"));
    assert!(!text.contains("playdqmj1-sim"));
    assert!(!text.contains("playdqmj1-proto"));
}

#[test]
fn sim_depends_only_on_formats_and_save() {
    let text = read_manifest("../sim/Cargo.toml");
    assert!(text.contains("playdqmj1-formats"));
    assert!(!text.contains("playdqmj1-nds"));
    assert!(!text.contains("playdqmj1-proto"));
}

#[test]
fn proto_depends_only_on_sim_and_save() {
    let text = read_manifest("../proto/Cargo.toml");
    assert!(text.contains("playdqmj1-sim"));
    assert!(!text.contains("playdqmj1-nds"));
    assert!(!text.contains("playdqmj1-formats"));
}
