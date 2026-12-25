//! The `catch` clauses that `SpringNoSwallowedTransactionException` is wrong about, which the effects run lists as
//! covered. Every line of the cases that ends in `// quiet` is one, and no other line is.
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

const QUIET: &str = "// quiet";

fn run(command: &mut Command) {
    let done = command.output().unwrap_or_else(|error| panic!("{command:?}: {error}"));
    assert!(
        done.status.success(),
        "{command:?}\n{}",
        String::from_utf8_lossy(&done.stderr)
    );
}

fn sources(folder: &str) -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/quiet_reads")
        .join(folder);
    let files = walkdir::WalkDir::new(root)
        .into_iter()
        .filter_map(Result::ok)
        .map(walkdir::DirEntry::into_path);
    files
        .filter(|file| file.extension().is_some_and(|extension| extension == "java"))
        .collect()
}

fn marked() -> BTreeSet<(String, u64)> {
    let mut found = BTreeSet::new();
    for file in sources("cases") {
        let name = file.file_name().expect("name").to_string_lossy().into_owned();
        let text = std::fs::read_to_string(&file).expect("case");
        let lines = text.lines().zip(1..).filter(|(line, _)| line.ends_with(QUIET));
        found.extend(lines.map(|(_, at)| (name.clone(), at)));
    }
    found
}

fn covered() -> BTreeSet<(String, u64)> {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("effects-quiet-reads");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("work folder");
    let (stubs, cases) = (root.join("stubs"), root.join("cases"));
    run(Command::new("javac")
        .args(["-proc:none", "-d"])
        .arg(&stubs)
        .args(sources("stubs")));
    let mut compile = Command::new("javac");
    run(compile
        .args(["-g", "-proc:none", "-cp"])
        .arg(&stubs)
        .arg("-d")
        .arg(&cases)
        .args(sources("cases")));
    let (input, output) = (root.join("input.txt"), root.join("effects.json"));
    let text = format!("main {}\nclasspath {}\n", cases.display(), stubs.display());
    std::fs::write(&input, text).expect("input");
    let mut engine = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"));
    run(engine
        .args(["effects", "--input"])
        .arg(&input)
        .arg("--output")
        .arg(&output));
    let report: Value = serde_json::from_str(&std::fs::read_to_string(&output).expect("report")).expect("json");
    let facts = report["covered"].as_array().expect("rows").iter();
    facts
        .filter(|fact| fact["rule"] == "SpringNoSwallowedTransactionException")
        .map(|fact| {
            (
                fact["fileName"].as_str().expect("file").to_string(),
                fact["line"].as_u64().expect("line"),
            )
        })
        .collect()
}

#[test]
fn only_reads_that_no_proxy_sees_are_covered() {
    assert_eq!(covered(), marked());
}
