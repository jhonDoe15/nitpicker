//! The engine's module resolution against nitpicker's TypeScript resolver, which asks the TypeScript compiler. The
//! projects are written to a temporary folder; the expected answers come from
//! `parity/typescript-module-resolution-expected.mts`.
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

/// Projects whose config holds a value or member that is not JSON: the compiler's expression parser decides what it
/// keeps, so the engine hands the files back instead of guessing.
const HANDED_BACK: [&str; 7] = [
    "random-config-0",
    "random-config-6",
    "random-config-7",
    "random-config-8",
    "random-config-9",
    "random-config-10",
    "random-config-11",
];

fn written(path: &Path, text: &str) -> bool {
    path.parent()
        .is_some_and(|parent| std::fs::create_dir_all(parent).is_ok())
        && std::fs::write(path, text).is_ok()
}

fn imports(specifiers: &[Value]) -> String {
    specifiers
        .iter()
        .map(|specifier| format!("import {specifier};\n"))
        .collect()
}

/// Writes the project under `root` and gives the probe files that could be written.
fn materialized(root: &Path, project: &Value) -> Vec<String> {
    for (file, text) in project["files"].as_object().expect("files") {
        match file.ends_with('/') {
            true => std::fs::create_dir_all(root.join(file)).expect("folder"),
            false => {
                written(&root.join(file), text.as_str().expect("text"));
            }
        }
    }
    let probes = project["probes"].as_object().expect("probes");
    let specifiers = |file: &String| probes[file].as_array().expect("specifiers").clone();
    probes
        .keys()
        .filter(|file| written(&root.join(file), &imports(&specifiers(file))))
        .cloned()
        .collect()
}

fn shown(root: &Path, found: &Value) -> Value {
    let Some(path) = found.as_str() else { return Value::Null };
    match Path::new(path).strip_prefix(root) {
        Ok(inside) => Value::from(inside.to_string_lossy().into_owned()),
        Err(_) => Value::from("<outside>"),
    }
}

#[test]
fn modules_resolve_to_the_files_the_typescript_compiler_picks() {
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let read =
        |path: &Path| -> Value { serde_json::from_str(&std::fs::read_to_string(path).expect("read")).expect("json") };
    let projects = read(&tests.join("fixtures").join("typescript-module-resolution.json"));
    let expected = read(&tests.join("expected").join("typescript-module-resolution.json"));
    let work = std::env::temp_dir().join(format!("nitpicker-engine-module-resolution-{}", std::process::id()));
    let mut probes: Vec<(String, String)> = Vec::new();
    for project in projects.as_array().expect("projects") {
        let name = project["name"].as_str().expect("name");
        probes.extend(
            materialized(&work.join(name), project)
                .into_iter()
                .map(|probe| (name.to_string(), probe)),
        );
    }
    let list = work.join("files.txt");
    let lines: Vec<String> = probes
        .iter()
        .map(|(name, probe)| work.join(name).join(probe).display().to_string())
        .collect();
    std::fs::write(&list, lines.join("\n")).expect("list");
    let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg("typescript-imports")
        .arg("--files")
        .arg(&list)
        .output()
        .expect("engine runs");
    assert!(output.status.success());
    let mut found: BTreeMap<(String, String, String), (Value, Value)> = BTreeMap::new();
    let mut handed_back: Vec<String> = Vec::new();
    for line in String::from_utf8(output.stdout).expect("text").lines().skip(1) {
        let row: Value = serde_json::from_str(line).expect("row");
        let fact = row.get("handBack").unwrap_or(&row);
        let file = fact["file"].as_str().expect("file");
        let (name, probe) = file
            .strip_prefix(&format!("{}/", work.display()))
            .and_then(|rest| rest.split_once('/'))
            .expect("probe");
        let root = work.join(name);
        if row.get("handBack").is_some() {
            handed_back.push(name.to_string());
            continue;
        }
        for import in row["imports"].as_array().expect("imports") {
            let key = (
                name.to_string(),
                probe.to_string(),
                import["source"].as_str().expect("source").to_string(),
            );
            found
                .entry(key)
                .or_insert((shown(&root, &import["file"]), shown(&root, &import["path"])));
        }
    }
    let _ = std::fs::remove_dir_all(&work);
    let differing: Vec<String> = expected
        .as_array()
        .expect("rows")
        .iter()
        .filter(|row| !handed_back.iter().any(|name| row["project"].as_str() == Some(name)))
        .filter_map(|row| {
            let key = (
                row["project"].as_str()?.to_string(),
                row["probe"].as_str()?.to_string(),
                row["source"].as_str()?.to_string(),
            );
            let got = found
                .get(&key)
                .cloned()
                .unwrap_or((Value::from("<none>"), Value::from("<none>")));
            (got != (row["file"].clone(), row["path"].clone()))
                .then(|| format!("{key:?}: expected {row}, found {got:?}"))
        })
        .collect();
    assert!(differing.is_empty(), "{}", differing.join("\n"));
    assert_eq!(handed_back, HANDED_BACK.map(String::from));
    assert_eq!(expected.as_array().expect("rows").len(), 886);
}
