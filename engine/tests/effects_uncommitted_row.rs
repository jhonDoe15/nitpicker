//! `AsyncReadBeforeCommit` (#4975): every method of `Reported` starts work that looks up a row its transaction has
//! not committed, every method of `Silent` looks like one that does. The cases are compiled by the test.
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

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
        .join("tests/fixtures/uncommitted_row")
        .join(folder);
    let files = walkdir::WalkDir::new(root)
        .into_iter()
        .filter_map(Result::ok)
        .map(walkdir::DirEntry::into_path);
    files
        .filter(|file| file.extension().is_some_and(|extension| extension == "java"))
        .collect()
}

fn work(name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("effects-uncommitted-row")
        .join(name);
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("work folder");
    folder
}

/// The rows of the rule on the cases, without the classes that `without` names.
fn rows(name: &str, without: &[&str]) -> Vec<Value> {
    let root = work(name);
    let (stubs, cases) = (root.join("stubs"), root.join("cases"));
    run(Command::new("javac")
        .args(["-proc:none", "-d"])
        .arg(&stubs)
        .args(sources("stubs")));
    let kept = |file: &PathBuf| !without.iter().any(|class| file.ends_with(format!("{class}.java")));
    let files = sources("cases").into_iter().filter(kept);
    run(Command::new("javac")
        .args(["-g", "-proc:none", "-cp"])
        .arg(&stubs)
        .arg("-d")
        .arg(&cases)
        .args(files));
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
    let violations = report["violations"].as_array().expect("rows").iter();
    violations
        .filter(|row| row["rule"] == "AsyncReadBeforeCommit")
        .cloned()
        .collect()
}

fn all() -> &'static [Value] {
    static ROWS: OnceLock<Vec<Value>> = OnceLock::new();
    ROWS.get_or_init(|| rows("all", &[]))
}

fn methods(rows: &[Value]) -> BTreeSet<&str> {
    rows.iter().filter_map(|row| row["method"].as_str()).collect()
}

#[test]
fn work_that_looks_up_a_row_before_its_commit_is_reported() {
    let expected = [
        "savedRow",
        "madeRow",
        "savedTwice",
        "built",
        "factory",
        "eitherNew",
        "foundOrNew",
        "eitherFoundOrNew",
        "foundOrBuilt",
        "foundOrDefault",
        "ownId",
        "asText",
        "exists",
        "requestsAfterwards",
        "ofCustomer",
        "persisted",
        "stage",
        "waitedFor",
        "executor",
        "anonymous",
        "thread",
        "event",
        "eventWithRow",
        "eventFilled",
        "eventBeforeCommit",
        "throughBean",
        "ownTransaction",
        "Template.inTemplate",
    ];
    let found = methods(all());
    let missed: Vec<_> = expected
        .iter()
        .filter(|name| !found.contains(&*format!("Reported.{name}")))
        .collect();
    assert!(missed.is_empty(), "missed {missed:?}");
    assert_eq!(
        all()
            .iter()
            .filter(|row| row["method"] == "Reported.ofCustomer")
            .count(),
        2
    );
    let more = [
        "helperLeavesTheId",
        "idFromTheInsert",
        "idOfALibrary",
        "recursive",
        "zeroId",
    ];
    assert!(
        more.iter().all(|name| found.contains(&*format!("ReportedToo.{name}"))),
        "{found:?}"
    );
}

#[test]
fn work_that_looks_like_it_is_left_alone() {
    let wrong: Vec<_> = methods(all())
        .into_iter()
        .filter(|method| !method.starts_with("Reported"))
        .collect();
    assert!(wrong.is_empty(), "wrong {wrong:?}");
}

#[test]
fn a_row_names_the_write_and_the_calls_to_the_lookup() {
    let row = all()
        .iter()
        .find(|row| row["method"] == "Reported.asText")
        .expect("row");
    assert_eq!(row["scope"], "@Transactional");
    assert_eq!(row["entity"], "Order");
    assert_eq!(row["write"], "Orders.save()");
    assert_eq!(
        row["path"],
        serde_json::json!(["Tasks.byText()", "Tasks.load()", "Orders.findById()"])
    );
}

#[test]
fn async_methods_run_in_the_caller_where_nothing_turns_them_on() {
    let rows = rows("off", &["Config"]);
    let expected = [
        "Reported.anonymous",
        "Reported.executor",
        "Reported.stage",
        "Reported.thread",
        "Reported.waitedFor",
    ];
    assert_eq!(methods(&rows), BTreeSet::from(expected));
}
