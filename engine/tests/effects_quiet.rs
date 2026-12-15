//! Shapes the effects rules used to report that are not defects, each next to the nearest shape that is.
//! `fixtures/effects/classes/quiet` is `fixtures/effects/src/quiet` compiled with
//! `javac -g -proc:none --release 21` against `stubs` (`Lineage` with `--release 8`), and `classes/apart` is
//! `src/apart` compiled against both.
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

/// I/O a `catch` reaches is I/O of the loop, in a helper or right in the loop, as an exception can be the usual
/// path; so is I/O in the `try` or in a `finally`, and a remote call in a `catch` under a lock is a call under it.
#[test]
fn io_a_handler_reaches_is_io_of_the_loop() {
    for method in ["onFailureEach", "handlerInLoop", "inTryEach", "finallyEach"] {
        assert!(reported("IoCallInLoop", &format!("Handlers.{method}")), "{method}: {:?}", rows());
    }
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
    assert!(!reported("IoCallInLoop", "Audit.creditedEach"), "{:?}", rows());
    assert!(reported("IoCallInLoop", "Audit.authoredEach"), "{:?}", rows());
    assert!(reported("IoCallInLoop", "Audit.maybeAuthoredEach"), "{:?}", rows());
    assert!(reported("IoCallInLoop", "Audit.freshEach"), "{:?}", rows());
    assert!(reported("IoCallInLoop", "Audit.overridableEach"), "{:?}", rows());
    assert!(reported("IoCallInLoop", "Audit.defaultedEach"), "{:?}", rows());
}

/// Waiting on its own async method from the blocking twin, or on one that no subclass can replace and that returns
/// a join of futures it maps a stream to, is not reported. Still reported: a single async call whose type has a
/// blocking twin, a fan-out a subclass may replace, a twin waiting on another instance's async call (also a private
/// one, an `invokespecial` before Java 11) or on its parent's through `super`, and an async method that only starts
/// calls per element on the side or retries in a loop.
#[test]
fn a_wait_on_a_fan_out_or_from_the_twin_itself_is_not_reported() {
    assert!(!reported("WaitOnAsyncTwin", "Vault.secret"), "{:?}", rows());
    assert!(!reported("WaitOnAsyncTwin", "Vault.secretElsewhere"), "{:?}", rows());
    assert!(reported("WaitOnAsyncTwin", "Vault.part"), "{:?}", rows());
    assert!(!reported("WaitOnAsyncTwin", "Vault.Open.secret"), "{:?}", rows());
    let still = ["Vault.Teller.secret", "Vault.Teller.notice", "Vault.Teller.retried", "Vault.Relay.part"];
    for method in still.into_iter().chain(["Vault.Hasty.secret", "Lineage.trace"]) {
        assert!(reported("WaitOnAsyncTwin", method), "{method}: {:?}", rows());
    }
}

/// A loop over a `static final` list or array set to literal elements, itself or as a stream, runs a number of
/// times the code fixes; one over a list filled at run time, set on one path only, given an array from elsewhere,
/// made by a look-alike `of`, an array whose length is read at run time, or a large array not filled with constants
/// still counts, and so do a loop that runs until data says so and only reads a fixed list and a loop over the entries
/// of a fixed map (its keys are fixed). A job over a fixed list still needs each item kept apart.
#[test]
fn a_loop_over_a_list_the_code_fixes_is_not_per_item() {
    assert!(!reported("IoCallInLoop", "Sweeper.scour"), "{:?}", rows());
    assert!(reported("JobLoopWithoutItemIsolation", "Sweeper.scour"), "{:?}", rows());
    assert!(reported("JobLoopWithoutItemIsolation", "Sweeper.scourEach"), "{:?}", rows());
    assert!(!reported("IoCallInLoop", "Batches.eachTable"), "{:?}", rows());
    assert!(!reported("IoCallInLoop", "Batches.eachKind"), "{:?}", rows());
    assert!(!reported("IoCallInLoop", "Batches.eachTableStream"), "{:?}", rows());
    assert!(!reported("IoCallInLoop", "Batches.eachShelfName"), "{:?}", rows());
    let still = ["eachFilled", "eachEither", "eachSized", "eachSpread", "eachNamed", "drain", "eachRowNamed"];
    for method in still.into_iter().chain(["eachBucket", "eachShelfEntry"]) {
        assert!(reported("IoCallInLoop", &format!("Batches.{method}")), "{method}: {:?}", rows());
    }
}

/// A query that a statement of its own gives a slice is the batching when the loop steps through slices: a stride it
/// moves itself (whole or element by element) or the parts of a partition. A query given one item, a fixed slice
/// next to an item of the loop or of a queue drain (also from a start set again each pass, or one part taken by a fixed
/// index), a stride of one, a piece of a split string, a slice query inside a loop or a lambda over other items, or a
/// query run for each element of a slice or part still counts.
#[test]
fn a_query_given_a_slice_by_its_own_statement_is_batched() {
    for method in ["Batches.eachSlice", "Batches.eachSliceRow", "Slices.eachPart", "Slices.eachSpan"] {
        assert!(!reported("IoCallInLoop", method), "{method}: {:?}", rows());
    }
    let still = ["eachIdOfPart", "drainSliced", "eachSingle", "eachOwnerStrided"];
    for method in still.into_iter().chain(["drainStartLocal", "drainFirstPart"]) {
        assert!(reported("IoCallInLoop", &format!("Slices.{method}")), "{method}: {:?}", rows());
    }
    assert!(reported("IoCallInLoop", "Batches.eachId"), "{:?}", rows());
    assert!(reported("IoCallInLoop", "Batches.eachUserWithDefaults"), "{:?}", rows());
    assert!(reported("IoCallInLoop", "Batches.eachLine"), "{:?}", rows());
    assert!(reported("IoCallInLoop", "Batches.eachTenantSliced"), "{:?}", rows());
    assert!(reported("IoCallInLoop", "Batches.eachIdOfSlice"), "{:?}", rows());
}

/// A call given a group of a map (through a stream over it) is one call per group; a call given a list that each
/// item carries, a copy of a list a lambda captured, or a copy of an outer loop's or lambda's element or of a split
/// string, made in an inner loop over other items, still is one call per item.
#[test]
fn a_call_per_group_of_a_map_is_batched() {
    assert!(!reported("IoCallInLoop", "Batches.eachGroup"), "{:?}", rows());
    assert!(reported("IoCallInLoop", "Batches.eachNoteOwnIds"), "{:?}", rows());
    for method in ["eachOwnerCopy", "eachNoteTagged", "eachGroupNote", "eachOwnerNote", "eachOwnerNoteLambda"] {
        assert!(reported("IoCallInLoop", &format!("Slices.{method}")), "{method}: {:?}", rows());
    }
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

/// A helper from another module is read through that module's summary, not its body, so a literal argument that
/// rules out its query there does not prune it: the loop over it is still reported, as the docs say.
#[test]
fn a_helper_from_another_module_keeps_the_branch_a_literal_rules_out() {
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
    assert!(methods.contains(&"Afar.creditEach"), "{methods:?}");
}
