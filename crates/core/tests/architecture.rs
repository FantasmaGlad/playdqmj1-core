use std::collections::BTreeSet;
use std::path::Path;

#[derive(Debug, Default, PartialEq, Eq)]
struct Dependencies {
    normal: BTreeSet<String>,
    dev: BTreeSet<String>,
    build: BTreeSet<String>,
}

fn declared(crate_dir: &str) -> Result<Dependencies, String> {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join(crate_dir)
        .join("Cargo.toml");
    let text = std::fs::read_to_string(&manifest).map_err(|err| format!("{crate_dir}: {err}"))?;
    let mut deps = Dependencies::default();
    let mut section = String::new();
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(header) = line.strip_prefix('[').and_then(|h| h.strip_suffix(']')) {
            header.trim().clone_into(&mut section);
            continue;
        }
        let set = match section.rsplit('.').next() {
            Some("dependencies") => &mut deps.normal,
            Some("dev-dependencies") => &mut deps.dev,
            Some("build-dependencies") => &mut deps.build,
            _ => continue,
        };
        let key = line
            .split(['=', '.'])
            .next()
            .map(str::trim)
            .filter(|key| !key.is_empty())
            .ok_or_else(|| format!("{crate_dir}: unreadable dependency line {line:?}"))?;
        set.insert(key.to_owned());
    }
    Ok(deps)
}

fn set(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

fn assert_layer(crate_dir: &str, normal: &[&str], dev: &[&str]) -> Result<(), String> {
    let actual = declared(crate_dir)?;
    let expected = Dependencies {
        normal: set(normal),
        dev: set(dev),
        build: BTreeSet::new(),
    };
    if actual == expected {
        Ok(())
    } else {
        Err(format!(
            "{crate_dir}: expected {expected:?}, found {actual:?}"
        ))
    }
}

#[test]
fn nds_depends_only_on_the_digest() -> Result<(), String> {
    assert_layer("nds", &["sha2"], &[])
}

#[test]
fn formats_reads_bytes_without_library_dependencies() -> Result<(), String> {
    assert_layer("formats", &[], &["playdqmj1-nds"])
}

#[test]
fn save_depends_only_on_formats() -> Result<(), String> {
    assert_layer("save", &["playdqmj1-formats"], &[])
}

#[test]
fn sim_depends_only_on_formats() -> Result<(), String> {
    assert_layer("sim", &["playdqmj1-formats"], &[])
}

#[test]
fn proto_depends_only_on_sim_and_the_digest() -> Result<(), String> {
    assert_layer("proto", &["playdqmj1-sim", "sha2"], &[])
}

#[test]
fn facade_reexports_every_library() -> Result<(), String> {
    assert_layer(
        "core",
        &[
            "playdqmj1-formats",
            "playdqmj1-nds",
            "playdqmj1-proto",
            "playdqmj1-save",
            "playdqmj1-sim",
        ],
        &[],
    )
}
