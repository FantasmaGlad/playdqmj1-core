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

type Layer = (
    &'static str,
    &'static [&'static str],
    &'static [&'static str],
);

const LAYERS: [Layer; 6] = [
    (
        "core",
        &[
            "playdqmj1-formats",
            "playdqmj1-nds",
            "playdqmj1-proto",
            "playdqmj1-save",
            "playdqmj1-sim",
        ],
        &[],
    ),
    ("formats", &[], &["playdqmj1-nds"]),
    ("nds", &["sha2"], &[]),
    ("proto", &["playdqmj1-sim", "sha2"], &[]),
    ("save", &["playdqmj1-formats"], &[]),
    ("sim", &["playdqmj1-formats"], &[]),
];

#[test]
fn each_crate_declares_the_dependencies_of_its_layer() -> Result<(), String> {
    for (crate_dir, normal, dev) in LAYERS {
        let expected = Dependencies {
            normal: set(normal),
            dev: set(dev),
            build: BTreeSet::new(),
        };
        assert_eq!(declared(crate_dir)?, expected, "{crate_dir}");
    }
    Ok(())
}

#[test]
fn every_crate_has_a_layer() -> std::io::Result<()> {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut found = BTreeSet::new();
    for entry in std::fs::read_dir(crates)? {
        let entry = entry?;
        if entry.path().join("Cargo.toml").is_file() {
            found.insert(entry.file_name().to_string_lossy().into_owned());
        }
    }
    assert_eq!(found, set(&LAYERS.map(|(crate_dir, ..)| crate_dir)));
    Ok(())
}
