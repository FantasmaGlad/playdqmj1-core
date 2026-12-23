use std::collections::BTreeSet;
use std::path::Path;

#[derive(Debug, Default, PartialEq, Eq)]
struct Dependencies {
    normal: BTreeSet<String>,
    dev: BTreeSet<String>,
    build: BTreeSet<String>,
}

impl Dependencies {
    fn of_kind(&mut self, table: &str) -> Option<&mut BTreeSet<String>> {
        match table {
            "dependencies" => Some(&mut self.normal),
            "dev-dependencies" => Some(&mut self.dev),
            "build-dependencies" => Some(&mut self.build),
            _ => None,
        }
    }

    fn enter(&mut self, header: &str) -> String {
        let bare = |part: &str| part.trim().trim_matches(['"', '\'']).to_owned();
        let mut parts = header.rsplit('.').map(bare);
        let last = parts.next().unwrap_or_default();
        if let Some(set) = parts.next().and_then(|table| self.of_kind(&table)) {
            set.insert(last);
            return String::new();
        }
        last
    }

    fn parse(manifest: &str) -> Result<Self, String> {
        let mut deps = Self::default();
        let mut section = String::new();
        for raw in manifest.lines() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let unreadable = || format!("unreadable line {line:?}");
            if let Some(header) = line.strip_prefix('[') {
                let header = header.strip_suffix(']').filter(|name| !name.contains('\\'));
                let header = header.ok_or_else(unreadable)?;
                section = deps.enter(header);
                continue;
            }
            let Some(set) = deps.of_kind(&section) else {
                if line.contains("dependencies") || line.contains('\\') {
                    return Err(unreadable());
                }
                continue;
            };
            let mut keys = line.split(['=', '.']).map(str::trim);
            let key = keys.next().filter(|key| !key.is_empty());
            set.insert(key.ok_or_else(unreadable)?.to_owned());
        }
        Ok(deps)
    }
}

fn declared(crate_dir: &str) -> Result<Dependencies, String> {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join(crate_dir)
        .join("Cargo.toml");
    let text = std::fs::read_to_string(&manifest).map_err(|err| format!("{crate_dir}: {err}"))?;
    Dependencies::parse(&text).map_err(|err| format!("{crate_dir}: {err}"))
}

#[test]
fn a_dependency_is_seen_in_every_form() {
    let read = |manifest: &str| Dependencies::parse(manifest);
    let one = |normal: &[&str], dev: &[&str], build: &[&str]| {
        Ok(Dependencies {
            normal: set(normal),
            dev: set(dev),
            build: set(build),
        })
    };
    for manifest in [
        "[dependencies]\na = \"1\"\n",
        "[dependencies]\na.workspace = true\n",
        "[dependencies.a]\nversion = \"1\"\npath = \"../a\"\n",
        "[ dependencies . \"a\" ]\nversion = \"1\"\n",
        "[\"dependencies\".a]\nversion = \"1\"\n",
        "['dependencies']\na = \"1\"\n",
        "[target.'cfg(unix)'.dependencies]\na = \"1\"\n",
        "[target.'cfg(unix)'.dependencies.a]\nversion = \"1\"\n",
    ] {
        assert_eq!(read(manifest), one(&["a"], &[], &[]), "{manifest}");
    }
    let others = "[dev-dependencies.a]\nversion = \"1\"\n[build-dependencies.b]\npath = \"b\"\n";
    assert_eq!(read(others), one(&[], &["a"], &["b"]));
    for manifest in [
        "dependencies.a = \"1\"\n",
        "dependencies = { a = \"1\" }\n",
        "[target.x86_64-pc-windows-msvc]\ndependencies.a = \"1\"\n",
        "[dependencies] # shared\na = \"1\"\n",
        "[target]\n'cfg(target_os = \"linux\")'.dependencies.a = { path = \"../a\" }\n",
        "[target]\n'cfg(unix)' = { dependencies = { a = \"1\" } }\n",
        "\"depend\\u0065ncies\".a = \"1\"\n",
        "[\"depend\\u0065ncies\".a]\nversion = \"1\"\n",
    ] {
        assert!(read(manifest).is_err(), "{manifest}");
    }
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

fn closures_taken(dir: &Path, found: &mut Vec<String>) -> std::io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            closures_taken(&path, found)?;
            continue;
        }
        let text = std::fs::read_to_string(&path)?;
        for (number, line) in (1..).zip(text.lines()) {
            if ["Fn(", "FnMut(", "FnOnce("]
                .iter()
                .any(|name| line.contains(name))
            {
                found.push(format!("{}:{number}: {}", path.display(), line.trim()));
            }
        }
    }
    Ok(())
}

#[test]
fn a_reader_takes_bytes_and_never_a_closure() -> std::io::Result<()> {
    let readers = Path::new(env!("CARGO_MANIFEST_DIR")).join("../formats/src");
    let mut found = Vec::new();
    closures_taken(&readers, &mut found)?;
    assert!(found.is_empty(), "{}", found.join("\n"));
    Ok(())
}
