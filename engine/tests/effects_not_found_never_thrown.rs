//! `NotFoundNeverThrown` (#6202): every line of the cases that ends in `// reported` is one finding, and no other line
//! is. The stubs, packed with the manifest of Spring Data JPA, stand for one version of it.
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

const REPORTED: &str = "// reported";

fn run(command: &mut Command) {
    let done = command.output().unwrap_or_else(|error| panic!("{command:?}: {error}"));
    assert!(
        done.status.success(),
        "{command:?}\n{}",
        String::from_utf8_lossy(&done.stderr)
    );
}

fn java_files(folder: &str) -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/not_found")
        .join(folder);
    walkdir::WalkDir::new(root)
        .into_iter()
        .filter_map(Result::ok)
        .map(walkdir::DirEntry::into_path)
        .filter(|file| file.extension().is_some_and(|end| end == "java"))
        .collect()
}

/// The files and lines of the cases that are marked, sorted.
fn marked() -> Vec<(String, u64)> {
    let mut found = Vec::new();
    for source in java_files("cases") {
        let text = std::fs::read_to_string(&source).expect("case");
        let name = source.file_name().expect("name").to_string_lossy().into_owned();
        let lines = text.lines().zip(1..).filter(|(line, _)| line.ends_with(REPORTED));
        found.extend(lines.map(|(_, at)| (name.clone(), at)));
    }
    found.sort();
    found
}

fn places(rows: &[Value]) -> Vec<(String, u64)> {
    let place = |row: &Value| {
        let name = row["fileName"].as_str().unwrap_or_default().to_string();
        (name, row["line"].as_u64().unwrap_or(0))
    };
    let mut found: Vec<(String, u64)> = rows
        .iter()
        .filter(|row| row["rule"] == "NotFoundNeverThrown")
        .map(place)
        .collect();
    found.sort();
    found
}

fn packed(root: &Path, stubs: &Path, title: &str, version: &str, content: &str) -> PathBuf {
    let name = title.replace(' ', "-");
    let (manifest, jar) = (root.join(format!("{name}.mf")), root.join(format!("{name}.jar")));
    let text = format!("Implementation-Title: {title}\nImplementation-Version: {version}\n");
    std::fs::write(&manifest, text).expect("manifest");
    run(Command::new("jar")
        .arg("cfm")
        .arg(&jar)
        .arg(&manifest)
        .arg("-C")
        .arg(stubs)
        .arg(content));
    jar
}

fn with_stores(name: &str, jpa: Option<&str>, jdbc: Option<&str>) -> Vec<Value> {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("effects-not-found-{name}"));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("work folder");
    let (stubs, classes) = (root.join("stubs"), root.join("classes"));
    run(Command::new("javac")
        .args(["-proc:none", "-d"])
        .arg(&stubs)
        .args(java_files("stubs")));
    run(Command::new("javac")
        .args(["-g", "-proc:none", "-cp"])
        .arg(&stubs)
        .arg("-d")
        .arg(&classes)
        .args(java_files("cases")));
    let (input, output) = (root.join("input.txt"), root.join("effects.json"));
    let support = |store: &str| format!("org/springframework/data/{store}/repository/support");
    let mut jars = Vec::new();
    if let Some(version) = jpa {
        jars.push(packed(&root, &stubs, "Spring Data JPA", version, &support("jpa")));
    }
    if let Some(version) = jdbc {
        jars.push(packed(&root, &stubs, "Spring Data JDBC", version, &support("jdbc")));
    }
    for store in ["jpa", "jdbc"] {
        std::fs::remove_dir_all(stubs.join(support(store))).expect("support classes");
    }
    let shared = root.join("shared.jar");
    run(Command::new("jar")
        .arg("cf")
        .arg(&shared)
        .arg("-C")
        .arg(&stubs)
        .arg("."));
    jars.push(shared);
    let mut lines = format!("main {}\n", classes.display());
    for jar in jars {
        lines.push_str(&format!("classpath {}\n", jar.display()));
    }
    std::fs::write(&input, lines).expect("input");
    run(Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["effects", "--input"])
        .arg(&input)
        .arg("--output")
        .arg(&output));
    let report: Value = serde_json::from_str(&std::fs::read_to_string(&output).expect("report")).expect("json");
    report["violations"].as_array().expect("rows").clone()
}

fn methods(rows: &[Value]) -> Vec<String> {
    let mut found: Vec<String> = rows
        .iter()
        .filter(|row| row["rule"] == "NotFoundNeverThrown")
        .map(|row| row["method"].as_str().unwrap_or_default().to_string())
        .collect();
    found.sort();
    found
}

#[test]
fn an_answer_that_delete_by_id_cannot_lead_to_is_reported() {
    assert_eq!(places(&with_stores("jpa", Some("3.0.2"), None)), marked());
}

#[test]
fn nothing_is_reported_where_delete_by_id_still_throws() {
    assert_eq!(places(&with_stores("old-jpa", Some("3.0.1"), None)), Vec::new());
}

#[test]
fn with_spring_data_jdbc_alone_only_the_plain_repository_is_reported() {
    let jdbc = methods(&with_stores("jdbc", None, Some("3.4.2")));
    assert_eq!(jdbc, ["Reported.plainRepository"]);
}

#[test]
fn a_store_that_still_throws_leaves_the_plain_repository_alone() {
    let both = methods(&with_stores("both", Some("3.0.1"), Some("3.4.2")));
    assert_eq!(both, Vec::<String>::new());
}
