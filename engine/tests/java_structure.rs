//! Runs `java-structure` on `tests/fixtures/java-structure` and compares both reports with what the JVM program
//! `StructureMetrics.java` wrote for it (`parity/java-structure/expected.sh` regenerates the expected files). The
//! JSON is compared as parsed values, so key order and spacing do not matter.
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn engine(project: &Path, structure: &Path, classes: &Path, roots: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["java-structure", "--structure"])
        .arg(structure)
        .arg("--classes")
        .arg(classes)
        .arg("--project")
        .arg(project)
        .args(roots)
        .output()
        .expect("engine runs")
}

fn json(path: &Path) -> Value {
    serde_json::from_str(&std::fs::read_to_string(path).expect("file")).expect("json")
}

fn scratch(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("nitpicker-engine-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("folder");
    folder
}

#[test]
fn structure_matches_the_jvm_program() {
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let out = scratch("java-structure");
    let (structure, classes) = (out.join("structure.json"), out.join("classes.json"));
    let run = engine(
        &tests.join("fixtures/java-structure"),
        &structure,
        &classes,
        &["src/main/java"],
    );
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let (structure, classes) = (json(&structure), json(&classes));
    for output in [&structure, &classes] {
        assert_eq!(
            (&output["schemaVersion"], &output["command"], &output["handBacks"]),
            (
                &Value::from(1),
                &Value::from("java-structure"),
                &Value::Array(Vec::new())
            )
        );
    }
    assert_eq!(
        structure["functions"],
        json(&tests.join("expected/java-structure.json"))
    );
    let expected_classes = json(&tests.join("expected/java-structure-classes.json"));
    assert_eq!(
        (&classes["files"], &classes["classes"]),
        (&expected_classes["files"], &expected_classes["classes"])
    );
    let _ = std::fs::remove_dir_all(out);
}

/// A file the grammar rejects leaves the module to the JVM program: status 3, the reason on stderr, no report.
#[test]
fn a_syntax_error_leaves_the_module_to_the_jvm_program() {
    let project = scratch("java-structure-broken");
    let sources = project.join("src/main/java");
    std::fs::create_dir_all(&sources).expect("folder");
    std::fs::write(sources.join("Broken.java"), "class Broken {\n  void run( {\n}\n").expect("source");
    let (structure, classes) = (project.join("structure.json"), project.join("classes.json"));
    let run = engine(&project, &structure, &classes, &["src/main/java"]);
    assert_eq!(run.status.code(), Some(3));
    assert!(String::from_utf8_lossy(&run.stderr).contains("Broken.java"));
    assert!(!structure.exists() && !classes.exists());
    let _ = std::fs::remove_dir_all(project);
}

/// A root that is a file is read as that file: a source folder with other folders inside is handed over in pieces.
#[test]
fn a_root_can_be_a_single_file() {
    let project = scratch("java-structure-file");
    std::fs::create_dir_all(project.join("demo")).expect("folder");
    for file in ["Main.java", "demo/Orders.java"] {
        std::fs::write(project.join(file), "class A {\n  void run() {\n  }\n}\n").expect("source");
    }
    let (structure, classes) = (project.join("structure.json"), project.join("classes.json"));
    let run = engine(&project, &structure, &classes, &["Main.java", "demo", "gone"]);
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let functions = json(&structure)["functions"]
        .as_array()
        .expect("functions")
        .iter()
        .map(|entry| entry["file"].clone())
        .collect::<Vec<_>>();
    assert_eq!(functions, ["Main.java", "demo/Orders.java"]);
    let _ = std::fs::remove_dir_all(project);
}
