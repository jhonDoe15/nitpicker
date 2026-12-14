//! `ThreadLocalNeverRemoved` reads every file of the run before it reports a field (#2009). The fixtures under
//! `fixtures/threadlocals` say on each field whether it is reported; the expected rows are written by hand from them.
use std::path::Path;
use std::process::Command;

fn rows(fixture: &str) -> Vec<(String, u64, u64)> {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures").join("threadlocals").join(fixture);
    let out = std::env::temp_dir().join(format!("nitpicker-engine-threadlocals-{fixture}-{}.json", std::process::id()));
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["--format", "legacy"])
        .arg(&source)
        .args(["--rules", "ThreadLocalNeverRemoved", "--out"])
        .arg(&out)
        .status()
        .expect("engine runs");
    assert!(status.success());
    let report: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_file(&out);
    let prefix = format!("{}/", source.display());
    report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .map(|finding| {
            let file = finding["file"].as_str().expect("file");
            (file.strip_prefix(&prefix).unwrap_or(file).to_string(), finding["line"].as_u64().expect("line"), finding["column"].as_u64().expect("column"))
        })
        .collect()
}

/// A field set and removed in different files, a cache with an initial value, `set(null)`, a restore in `finally`,
/// a field handed out or passed on, an anonymous subclass, a `set` in `main` or in a `Thread` subclass are not
/// reported; a field set and never removed anywhere is, at its name, an instance field set through `this` included.
#[test]
fn a_thread_local_set_and_never_removed_in_the_project_is_reported_at_the_field() {
    let found = rows("leaks");
    let expected: Vec<(String, u64, u64)> = [
        ("shop/context/LocaleHandler.java", 6, 39),
        ("shop/context/RequestContext.java", 8, 38),
        ("shop/context/RequestContext.java", 10, 57),
        ("shop/netty/Channels.java", 7, 50),
    ]
    .into_iter()
    .map(|(file, line, column)| (file.to_string(), line, column))
    .collect();
    assert_eq!(found, expected);
}

/// `FastThreadLocal.removeAll()` anywhere in the run clears every Netty `FastThreadLocal` of the thread.
#[test]
fn fast_thread_local_remove_all_clears_every_fast_thread_local() {
    assert_eq!(rows("removeall"), Vec::<(String, u64, u64)>::new());
}
