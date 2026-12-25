//! `ThreadLocalNeverRemoved` reads every file of the run before it reports a field (#2009). The fixtures under
//! `fixtures/threadlocals` say on each field whether it is reported; the expected rows are written by hand from them.
//! In `leaks`, `shop/` stands for the main sources and `test/` for the test sources of a module.
use std::path::{Path, PathBuf};
use std::process::Command;

type Row = (String, u64, u64);

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("threadlocals")
        .join(name)
}

fn rows(name: &str, main_roots: &[PathBuf]) -> Vec<Row> {
    let source = fixture(name);
    let out = std::env::temp_dir().join(format!(
        "nitpicker-engine-threadlocals-{name}-{}-{}.json",
        main_roots.len(),
        std::process::id()
    ));
    let mut command = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"));
    command
        .arg(&source)
        .args(["--rules", "ThreadLocalNeverRemoved", "--out"])
        .arg(&out);
    if !main_roots.is_empty() {
        command
            .arg("--main-roots")
            .arg(std::env::join_paths(main_roots).expect("paths"));
    }
    assert!(command.status().expect("engine runs").success());
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_file(&out);
    let prefix = format!("{}/", source.display());
    report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .map(|finding| {
            let file = finding["file"].as_str().expect("file");
            (
                file.strip_prefix(&prefix).unwrap_or(file).to_string(),
                finding["line"].as_u64().expect("line"),
                finding["column"].as_u64().expect("column"),
            )
        })
        .collect()
}

fn expected(rows: &[(&str, u64, u64)]) -> Vec<Row> {
    rows.iter()
        .map(|(file, line, column)| (file.to_string(), *line, *column))
        .collect()
}

/// A field set and removed in different files, a public field, a cache with an initial value, `set(null)`, a
/// restore in `finally`, a field handed out or passed on, an anonymous subclass, a `set` in `main` or in a `Thread`
/// subclass are not reported; a private or package-private field set and never removed anywhere is, at its name.
/// With no `--main-roots`, the remove in `test/` counts, so `RequestContext.LOCALE` is not reported.
#[test]
fn a_thread_local_set_and_never_removed_in_the_project_is_reported_at_the_field() {
    assert_eq!(
        rows("leaks", &[]),
        expected(&[
            ("shop/context/LocaleHandler.java", 6, 39),
            ("shop/context/RequestContext.java", 10, 57),
            ("shop/netty/Channels.java", 7, 50)
        ])
    );
}

/// With `--main-roots`, files outside the roots neither report nor clear: the test's `LOCALE.remove()` no longer
/// counts, so `LOCALE` is reported too.
#[test]
fn only_files_under_the_main_roots_count() {
    assert_eq!(
        rows("leaks", &[fixture("leaks").join("shop")]),
        expected(&[
            ("shop/context/LocaleHandler.java", 6, 39),
            ("shop/context/RequestContext.java", 8, 38),
            ("shop/context/RequestContext.java", 10, 57),
            ("shop/netty/Channels.java", 7, 50),
        ])
    );
}

/// `FastThreadLocal.removeAll()` anywhere in the run clears every Netty `FastThreadLocal` of the thread.
#[test]
fn fast_thread_local_remove_all_clears_every_fast_thread_local() {
    assert_eq!(rows("removeall", &[]), Vec::<Row>::new());
}

/// A static or private setter that only passes its parameter on to `set` clears the field where any file calls it
/// with `null`, at a reset hook or in a `finally` block (#4051): `Acorn`, `Forecast`, `Compost` (a
/// `parameter == null ? null : ...` setter) and `Wheelbarrow` (a private instance setter called in its own class) are
/// not reported. A setter only called with a value (`Rake`), restored through with a saved value (`Plot`), one that
/// wraps its argument so `null` still leaves a value (`Hose`), one that gives `null` on a test other than a null check
/// (`Pail`), an overloaded setter (`Shed`), an instance setter a subclass may override (`Trowel`), null calls only in
/// a lambda or an anonymous class, which may run on another thread (`Sprinkler`), and a list and a map that request
/// code fills and nothing clears (`Almanac`, `Orchard`) are.
#[test]
fn a_setter_called_with_null_anywhere_clears_the_field() {
    assert_eq!(
        rows("setters", &[]),
        expected(&[
            ("shop/scope/Almanac.java", 8, 52),
            ("shop/scope/Hose.java", 5, 46),
            ("shop/scope/Orchard.java", 8, 60),
            ("shop/scope/Pail.java", 5, 46),
            ("shop/scope/Plot.java", 5, 46),
            ("shop/scope/Rake.java", 5, 44),
            ("shop/scope/Shed.java", 5, 46),
            ("shop/scope/Sprinkler.java", 7, 49),
            ("shop/scope/Trowel.java", 5, 46),
        ])
    );
}
