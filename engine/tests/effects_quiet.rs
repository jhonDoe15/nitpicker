//! Shapes the effects rules used to report that are not defects, each next to the nearest shape that is.
//! `fixtures/effects/classes/quiet` is `fixtures/effects/src/quiet` compiled with
//! `javac -g -proc:none --release 21` against `stubs`, and `classes/apart` is `src/apart` compiled against both.
use serde_json::Value;
use std::path::Path;
use std::process::Command;
use std::sync::OnceLock;

/// The report of the fixture module, from one run of the engine.
fn report() -> &'static Value {
    static REPORT: OnceLock<Value> = OnceLock::new();
    REPORT.get_or_init(|| {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/effects/classes");
        let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("effects-quiet");
        std::fs::create_dir_all(&folder).expect("work folder");
        let (input, output) = (folder.join("input.txt"), folder.join("effects.json"));
        let text = format!("main {}\nclasspath {}\n", root.join("quiet").display(), root.join("stubs").display());
        std::fs::write(&input, text).expect("input");
        let _ = std::fs::remove_file(&output);
        let run = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
            .args(["effects", "--input", input.to_str().expect("path"), "--output", output.to_str().expect("path")])
            .output()
            .expect("engine runs");
        // A failed run leaves no report, so reading it below fails with the engine's stderr.
        let report = std::fs::read_to_string(&output).unwrap_or_else(|_| {
            panic!("engine failed: {}", String::from_utf8_lossy(&run.stderr))
        });
        serde_json::from_str(&report).expect("json")
    })
}

/// The violations as `(rule, method)`.
fn rows() -> Vec<(String, String)> {
    let row = |row: &Value| (row["rule"].as_str().unwrap_or("").into(), row["method"].as_str().unwrap_or("").into());
    report()["violations"].as_array().expect("rows").iter().map(row).collect()
}

fn reported(rule: &str, method: &str) -> bool {
    rows().iter().any(|(found, at)| found == rule && at == method)
}

/// I/O only a `catch` reaches, in a helper or right in the loop (also from a lambda made in the handler), is not
/// I/O of the loop; I/O in the `try` or in a `finally` still is, and a remote call in a `catch` under a lock is still
/// a call under the lock.
#[test]
fn io_only_a_handler_reaches_is_not_io_of_the_loop() {
    assert!(!reported("IoCallInLoop", "Handlers.onFailureEach"), "{:?}", rows());
    assert!(!reported("IoCallInLoop", "Handlers.handlerInLoop"), "{:?}", rows());
    assert!(reported("IoCallInLoop", "Handlers.inTryEach"), "{:?}", rows());
    assert!(reported("IoCallInLoop", "Handlers.finallyEach"), "{:?}", rows());
    assert!(reported("RemoteCallUnderLock", "Handlers.lockedOnFailure"), "{:?}", rows());
}

/// A literal `null` passed on through overloads, or a literal `true`, rules out the branch with the query of a
/// method no subclass can replace; a parameter, a local that is `null` on one path only, a literal `false` that takes
/// the query, a method a subclass overrides, and a parameter set again before the test do not.
#[test]
fn a_literal_that_rules_out_the_query_branch_is_followed() {
    assert!(!reported("IoCallInLoop", "Audit.anonymousEach"), "{:?}", rows());
    assert!(!reported("IoCallInLoop", "Audit.rememberedEach"), "{:?}", rows());
    assert!(!reported("IoCallInLoop", "Audit.unmentionedEach"), "{:?}", rows());
    assert!(reported("IoCallInLoop", "Audit.authoredEach"), "{:?}", rows());
    assert!(reported("IoCallInLoop", "Audit.maybeAuthoredEach"), "{:?}", rows());
    assert!(reported("IoCallInLoop", "Audit.freshEach"), "{:?}", rows());
    assert!(reported("IoCallInLoop", "Audit.overridableEach"), "{:?}", rows());
    assert!(reported("IoCallInLoop", "Audit.defaultedEach"), "{:?}", rows());
}

/// Waiting on its own async method from the blocking twin, or on one that no subclass can replace and that returns
/// a join of futures it maps a stream to, is not reported. Still reported: a single async call whose type has a
/// blocking twin, a fan-out a subclass may replace, a twin waiting on another instance's async call, and an async
/// method that only starts calls per element on the side or retries in a loop.
#[test]
fn a_wait_on_a_fan_out_or_from_the_twin_itself_is_not_reported() {
    assert!(!reported("WaitOnAsyncTwin", "Vault.secret"), "{:?}", rows());
    assert!(!reported("WaitOnAsyncTwin", "Vault.secretElsewhere"), "{:?}", rows());
    assert!(reported("WaitOnAsyncTwin", "Vault.part"), "{:?}", rows());
    assert!(!reported("WaitOnAsyncTwin", "Vault.Open.secret"), "{:?}", rows());
    for method in ["Vault.Teller.secret", "Vault.Teller.notice", "Vault.Teller.retried", "Vault.Relay.part"] {
        assert!(reported("WaitOnAsyncTwin", method), "{method}: {:?}", rows());
    }
}

/// A loop over a `static final` list or array set to literal elements, itself or as a stream, runs a number of
/// times the code fixes; one over a list filled at run time, set on one path only, given an array from elsewhere,
/// made by a look-alike `of`, or an array whose length is read at run time still counts, and so does a loop that runs
/// until data says so and only reads a fixed list.
#[test]
fn a_loop_over_a_list_the_code_fixes_is_not_per_item() {
    assert!(!reported("IoCallInLoop", "Batches.eachTable"), "{:?}", rows());
    assert!(!reported("IoCallInLoop", "Batches.eachKind"), "{:?}", rows());
    assert!(!reported("IoCallInLoop", "Batches.eachTableStream"), "{:?}", rows());
    for method in ["eachFilled", "eachEither", "eachSized", "eachSpread", "eachNamed", "drain", "eachRowNamed"] {
        assert!(reported("IoCallInLoop", &format!("Batches.{method}")), "{method}: {:?}", rows());
    }
}

/// A query that a statement of its own in a stride loop gives a slice, whole or element by element, is the
/// batching; a query given one item, a fixed slice next to an item of the loop, a piece of a split string, a slice
/// query inside a loop over other items, or a query run for each element of a slice still counts.
#[test]
fn a_query_given_a_slice_by_its_own_statement_is_batched() {
    assert!(!reported("IoCallInLoop", "Batches.eachSlice"), "{:?}", rows());
    assert!(!reported("IoCallInLoop", "Batches.eachSliceRow"), "{:?}", rows());
    assert!(reported("IoCallInLoop", "Batches.eachId"), "{:?}", rows());
    assert!(reported("IoCallInLoop", "Batches.eachUserWithDefaults"), "{:?}", rows());
    assert!(reported("IoCallInLoop", "Batches.eachLine"), "{:?}", rows());
    assert!(reported("IoCallInLoop", "Batches.eachTenantSliced"), "{:?}", rows());
    assert!(reported("IoCallInLoop", "Batches.eachIdOfSlice"), "{:?}", rows());
}

/// A call given a group of a map (through a stream over it) is one call per group; a call given a list that each
/// item carries still is one call per item.
#[test]
fn a_call_per_group_of_a_map_is_batched() {
    assert!(!reported("IoCallInLoop", "Batches.eachGroup"), "{:?}", rows());
    assert!(reported("IoCallInLoop", "Batches.eachNoteOwnIds"), "{:?}", rows());
}

/// A loop that leaves on what its call returned and passes on a cursor taken from that result pages; one that moves
/// its argument on its own, one whose call takes the loop's item, and one that feeds a save its own result while it
/// walks a list do not.
#[test]
fn a_loop_that_passes_on_a_cursor_from_the_result_pages() {
    assert!(!reported("IoCallInLoop", "Batches.pagesByCursor"), "{:?}", rows());
    assert!(reported("IoCallInLoop", "Batches.pagesWithoutCursor"), "{:?}", rows());
    assert!(reported("IoCallInLoop", "Batches.pagesPerNote"), "{:?}", rows());
    assert!(reported("IoCallInLoop", "Batches.savesChained"), "{:?}", rows());
}

/// A helper from another module is read through that module's summary, which counts I/O in a handler: the loop over
/// it is still reported, as the docs say.
#[test]
fn a_helper_from_another_module_keeps_its_handler_io() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/effects/classes");
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("effects-apart");
    std::fs::create_dir_all(&folder).expect("work folder");
    let path = |name: &str| root.join(name).to_str().expect("text").to_string();
    let (quiet, stubs, apart) = (path("quiet"), path("stubs"), path("apart"));
    let module = |id: &str, main: &str, classpath: Vec<&str>, dependency: Vec<&str>| {
        let output = folder.join(format!("{id}.json"));
        serde_json::json!({ "id": id, "main": [main], "classpath": classpath, "dependency": dependency,
            "output": output, "dump": folder.join(format!("{id}.dump")) })
    };
    let modules =
        [module("apart", &apart, vec![&quiet, &stubs], vec![&quiet]), module("quiet", &quiet, vec![&stubs], vec![])];
    let request = folder.join("request.json");
    std::fs::write(&request, serde_json::json!({ "modules": modules }).to_string()).expect("request");
    let _ = std::fs::remove_file(folder.join("apart.json"));
    let run = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine")).arg("effects").arg(&request).output().expect("runs");
    let text = std::fs::read_to_string(folder.join("apart.json"))
        .unwrap_or_else(|_| panic!("engine failed: {}", String::from_utf8_lossy(&run.stderr)));
    let report: Value = serde_json::from_str(&text).expect("json");
    let rows = report["violations"].as_array().expect("rows");
    let methods: Vec<&str> = rows.iter().filter_map(|row| row["method"].as_str()).collect();
    assert!(methods.contains(&"Elsewhere.keepEach"), "{methods:?}");
}
