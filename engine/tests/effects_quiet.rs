//! Shapes the effects rules used to report that are not defects, each next to the nearest shape that is.
//! `fixtures/effects/classes/quiet` is `fixtures/effects/src/quiet` compiled with
//! `javac -g -proc:none --release 21` against `stubs` (`Lineage` with `--release 8`, `ChunkParts.kt` with `kotlinc`
//! 2.0.21), and `classes/apart` is `src/apart` compiled against both.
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
        let text = format!(
            "main {}\nclasspath {}\n",
            root.join("quiet").display(),
            root.join("stubs").display()
        );
        std::fs::write(&input, text).expect("input");
        let _ = std::fs::remove_file(&output);
        let run = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
            .args([
                "effects",
                "--input",
                input.to_str().expect("path"),
                "--output",
                output.to_str().expect("path"),
            ])
            .output()
            .expect("engine runs");
        // A failed run leaves no report, so reading it below fails with the engine's stderr.
        let report = std::fs::read_to_string(&output)
            .unwrap_or_else(|_| panic!("engine failed: {}", String::from_utf8_lossy(&run.stderr)));
        serde_json::from_str(&report).expect("json")
    })
}

/// The violations as `(rule, method)`.
fn rows() -> Vec<(String, String)> {
    let row = |row: &Value| {
        (
            row["rule"].as_str().unwrap_or("").into(),
            row["method"].as_str().unwrap_or("").into(),
        )
    };
    report()["violations"]
        .as_array()
        .expect("rows")
        .iter()
        .map(row)
        .collect()
}

fn reported(rule: &str, method: &str) -> bool {
    rows().iter().any(|(found, at)| found == rule && at == method)
}

/// I/O only a `catch` reaches runs on the failure path, not once per item: the loop rule leaves it out, in a helper or
/// right in the loop; I/O in the `try`, in a `finally`, or in a loop or `forEach` inside the `catch` still counts.
/// Under a lock, a remote call in a `catch` still holds the lock.
#[test]
fn io_only_a_handler_reaches_is_not_io_of_the_loop() {
    for method in ["onFailureEach", "handlerInLoop"] {
        assert!(
            !reported("IoCallInLoop", &format!("Handlers.{method}")),
            "{method}: {:?}",
            rows()
        );
    }
    for method in ["inTryEach", "finallyEach", "streamInHandler", "loopInHandler"] {
        assert!(
            reported("IoCallInLoop", &format!("Handlers.{method}")),
            "{method}: {:?}",
            rows()
        );
    }
    assert!(
        reported("RemoteCallUnderLock", "Handlers.lockedOnFailure"),
        "{:?}",
        rows()
    );
}

/// A function object kept for later (stored in a field, handed to a setter, given to a cache as its loader) does
/// not run where it is made; one run there, returned to the caller, returned and called, run through the field it
/// was stored in, or run by the setter it was handed to still counts.
#[test]
fn a_function_object_kept_for_later_is_not_run_per_item() {
    for method in ["storedEach", "handedEach", "cachedEach", "lazyCachedEach", "loaderEach"] {
        assert!(
            !reported("IoCallInLoop", &format!("Deferred.{method}")),
            "{method}: {:?}",
            rows()
        );
    }
    let run = [
        "runNowEach",
        "returnedEach",
        "calledEach",
        "storedAndRunEach",
        "handedAndFiredEach",
    ];
    let run = run.into_iter().chain(["handedToRunnerEach"]);
    for method in run {
        assert!(
            reported("IoCallInLoop", &format!("Deferred.{method}")),
            "{method}: {:?}",
            rows()
        );
    }
}

/// A lookup run only for a key a map does not hold yet and then put under that key, or given to `computeIfAbsent`,
/// runs once per distinct key; a lookup put under another key, under a key read with `next()` twice, or through a map
/// made again for each item (also in a helper called per item) still counts. A call given the value of an entry of a
/// stream over a map's entries is one call per group, and a loop over the entries of a fixed map is fixed; a lookup
/// per item of an entry's value, or per item of a list inside a fixed list, still counts.
#[test]
fn a_lookup_per_distinct_key_or_group_is_not_per_item() {
    for method in [
        "rememberEach",
        "computeEach",
        "computeLambdaEach",
        "groupsByStream",
        "eachShelfEntry",
    ] {
        assert!(
            !reported("IoCallInLoop", &format!("Remembered.{method}")),
            "{method}: {:?}",
            rows()
        );
    }
    let repeated = [
        "rememberOtherKey",
        "groupItemsByStream",
        "freshMapEach",
        "freshCheckEach",
        "helperMapEach",
    ];
    let repeated = repeated.into_iter().chain(["nextKeyEach", "nestedFixedEach"]);
    for method in repeated {
        assert!(
            reported("IoCallInLoop", &format!("Remembered.{method}")),
            "{method}: {:?}",
            rows()
        );
    }
}

/// A call in a loop to a project method that, with the project methods it calls, calls only the JDK is recorded as
/// doing no I/O, so the PMD rule's finding on that line (matched by the receiver's name) is dropped; a project method
/// that queries is reported, and one that reads files or that a subclass overrides is not recorded as doing none.
#[test]
fn a_project_helper_that_calls_only_the_jdk_is_recorded_as_no_io() {
    let none = |row: &Value| row["className"] == "quiet.Remembered" && row["kind"] == "none" && row["line"] == 126;
    let covered = report()["covered"].as_array().expect("covered");
    assert!(
        covered.iter().any(|row| none(row) && row["verdict"] == "exempt"),
        "{covered:?}"
    );
    assert!(reported("IoCallInLoop", "Remembered.storedEach"), "{:?}", rows());
    for line in [136, 146, 156] {
        let row = |row: &&Value| row["className"] == "quiet.Remembered" && row["line"] == line;
        assert!(
            !covered.iter().any(|found| row(&found) && found["kind"] == "none"),
            "{line}: {covered:?}"
        );
    }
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
    let still = [
        "Vault.Teller.secret",
        "Vault.Teller.notice",
        "Vault.Teller.retried",
        "Vault.Relay.part",
    ];
    for method in still.into_iter().chain(["Vault.Hasty.secret", "Lineage.trace"]) {
        assert!(reported("WaitOnAsyncTwin", method), "{method}: {:?}", rows());
    }
}

/// A loop over a `static final` list or array set to literal elements, itself or as a stream, runs a number of
/// times the code fixes; one over a list filled at run time, set on one path only, given an array from elsewhere,
/// made by a look-alike `of`, an array whose length is read at run time, or a large array not filled with constants
/// still counts, and so does a loop that runs until data says so and only reads a fixed list; a loop over the entries
/// of a fixed map is fixed too. A job over a fixed list still needs each item kept apart.
#[test]
fn a_loop_over_a_list_the_code_fixes_is_not_per_item() {
    assert!(!reported("IoCallInLoop", "Sweeper.scour"), "{:?}", rows());
    assert!(reported("JobLoopWithoutItemIsolation", "Sweeper.scour"), "{:?}", rows());
    assert!(
        reported("JobLoopWithoutItemIsolation", "Sweeper.scourEach"),
        "{:?}",
        rows()
    );
    assert!(!reported("IoCallInLoop", "Batches.eachTable"), "{:?}", rows());
    assert!(!reported("IoCallInLoop", "Batches.eachKind"), "{:?}", rows());
    assert!(!reported("IoCallInLoop", "Batches.eachTableStream"), "{:?}", rows());
    assert!(!reported("IoCallInLoop", "Batches.eachShelfName"), "{:?}", rows());
    assert!(!reported("IoCallInLoop", "Batches.eachShelfEntry"), "{:?}", rows());
    let still = [
        "eachFilled",
        "eachEither",
        "eachSized",
        "eachSpread",
        "eachNamed",
        "drain",
        "eachRowNamed",
    ];
    for method in still.into_iter().chain(["eachBucket"]) {
        assert!(
            reported("IoCallInLoop", &format!("Batches.{method}")),
            "{method}: {:?}",
            rows()
        );
    }
}

/// A worker's loop that runs until it is told to stop (a boolean field, `isShutdown()`, or no exit at all) is the
/// worker's life, not a loop over items: the loop rule leaves it out in a `run()`. A loop over the batch the worker
/// took still counts, and so do the same loop in a method no worker runs, a counted loop in a `run()`, a loop on a flag
/// it sets itself and one on a project's own `isClosed()`.
#[test]
fn a_worker_loop_until_stopped_is_not_per_item() {
    for method in ["run", "Watcher.run", "Spinner.run"] {
        assert!(
            !reported("IoCallInLoop", &format!("Pollers.{method}")),
            "{method}: {:?}",
            rows()
        );
    }
    for method in ["Batcher.run", "drain", "Counter.run", "Reader.run", "Paged.run"] {
        assert!(
            reported("IoCallInLoop", &format!("Pollers.{method}")),
            "{method}: {:?}",
            rows()
        );
    }
}

/// A query that a statement of its own gives a slice is the batching when the loop steps through slices: a stride it
/// moves itself (whole or element by element) or the parts of a partition. A query given one item, a fixed slice
/// next to an item of the loop or of a queue drain (also from a start set again each pass or worked out from the
/// item, or one part taken by a fixed index), a stride of one, a piece of a split string, a slice query inside a loop
/// or a lambda over other items, or a query run for each element of a slice or part still counts.
#[test]
fn a_query_given_a_slice_by_its_own_statement_is_batched() {
    for method in [
        "Batches.eachSlice",
        "Batches.eachSliceRow",
        "Slices.eachPart",
        "Slices.eachSpan",
    ] {
        assert!(!reported("IoCallInLoop", method), "{method}: {:?}", rows());
    }
    let still = [
        "eachIdOfPart",
        "drainSliced",
        "eachSingle",
        "eachOwnerRest",
        "eachOwnerStrided",
    ];
    for method in still.into_iter().chain(["drainStartLocal", "drainFirstPart"]) {
        assert!(
            reported("IoCallInLoop", &format!("Slices.{method}")),
            "{method}: {:?}",
            rows()
        );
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
    for method in [
        "eachOwnerCopy",
        "eachNoteTagged",
        "eachGroupNote",
        "eachOwnerNote",
        "eachOwnerNoteLambda",
    ] {
        assert!(
            reported("IoCallInLoop", &format!("Slices.{method}")),
            "{method}: {:?}",
            rows()
        );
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
    let modules = [
        module("apart", &apart, vec![&quiet, &stubs], vec![&quiet]),
        module("quiet", &quiet, vec![&stubs], vec![]),
    ];
    let request = folder.join("request.json");
    std::fs::write(&request, serde_json::json!({ "modules": modules }).to_string()).expect("request");
    let _ = std::fs::remove_file(folder.join("apart.json"));
    let run = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg("effects")
        .arg(&request)
        .output()
        .expect("runs");
    let text = std::fs::read_to_string(folder.join("apart.json"))
        .unwrap_or_else(|_| panic!("engine failed: {}", String::from_utf8_lossy(&run.stderr)));
    let report: Value = serde_json::from_str(&text).expect("json");
    let rows = report["violations"].as_array().expect("rows");
    let methods: Vec<&str> = rows.iter().filter_map(|row| row["method"].as_str()).collect();
    assert!(methods.contains(&"Afar.creditEach"), "{methods:?}");
}

/// A `synchronized` loader that only a memoizing supplier runs, through a method reference or a lambda, holds back no
/// other caller while it makes a remote call (#4210). Still reported: a loader whose class has another `synchronized`
/// method or block on the same monitor, and one that other code also calls directly.
#[test]
fn a_loader_only_a_memoizing_supplier_runs_is_not_a_remote_call_under_lock() {
    for class in ["Memo", "Wrapped"] {
        assert!(
            !reported("RemoteCallUnderLock", &format!("Loaders.{class}.load")),
            "{class}: {:?}",
            rows()
        );
    }
    for class in ["Shared", "Direct", "Blocked"] {
        assert!(
            reported("RemoteCallUnderLock", &format!("Loaders.{class}.load")),
            "{class}: {:?}",
            rows()
        );
    }
}

fn check(rule: &str, class: &str, quiet: &[&str], loud: &[&str]) {
    for method in quiet {
        assert!(!reported(rule, &format!("{class}.{method}")), "{method}: {:?}", rows());
    }
    for method in loud {
        assert!(reported(rule, &format!("{class}.{method}")), "{method}: {:?}", rows());
    }
}

/// A call that leaves its loop whenever it succeeds (returned from a fallback loop, or followed by a `break`) runs
/// once; a loop that goes on after a successful call, also through an outer loop or a lambda, still runs per item.
#[test]
fn a_call_that_leaves_the_loop_on_success_is_not_per_item() {
    let loud = ["everyMirror", "firstPresent", "onePerGroup", "mapped"];
    check("IoCallInLoop", "Attempts", &["firstAnswer", "stopOnSuccess"], &loud);
}

/// A private helper of a class that implements a client interface is remote only when its body is.
#[test]
fn a_private_helper_of_a_client_is_remote_only_by_its_body() {
    check(
        "IoCallInLoop",
        "Relay",
        &["measure"],
        &["forward", "sendEach", "unaryEach"],
    );
}

/// A jOOQ builder step runs nothing; `execute` and `fetch` do.
#[test]
fn building_a_jooq_query_is_not_io() {
    let loud = ["insertedEach", "readEach", "rawEach", "batchedEach"];
    check("IoCallInLoop", "Statements", &["collected", "prepared"], &loud);
}

/// Deleting what was read is idempotent; a delete next to another write, and an insert, are not.
#[test]
fn a_delete_of_what_was_read_is_not_a_race() {
    check(
        "CheckThenWriteWithoutLock",
        "Purges",
        &["purgeAll", "purgeOne"],
        &["replaceOne", "createOne"],
    );
}

/// The last `parallel` or `sequential` on a pipeline decides for all of its steps (#3532): a remote call per element of
/// a pipeline that ends up sequential, or parallel on one way only, is reported, one of a pipeline that ends up
/// parallel is not.
#[test]
fn the_last_mode_of_a_stream_decides_whether_its_calls_run_at_once() {
    let quiet = [
        "parallelEach",
        "parallelAgainEach",
        "parallelLaterEach",
        "parallelInLocalEach",
    ];
    let loud = [
        "sequentialEach",
        "sequentialLaterEach",
        "maybeParallelEach",
        "maybeParallelReturned",
        "pulledEach",
    ];
    check("IoCallInLoop", "Pipelines", &quiet, &loud);
    assert!(reported("IoCallInLoop", "Pipelines.otherParallelEach"), "{:?}", rows());
}

/// A concrete method that every subclass replaces with a query is I/O for its callers when nothing makes the class
/// itself (#4324). Not reported: a class the code makes, whose constructor or class literal it names or that
/// carries an annotation, a method one subclass keeps in memory, and a `super.` call, which runs the method it names.
/// `SiteRepository`, whose subclass queries, is such a class too.
#[test]
fn a_method_every_subclass_replaces_with_a_query_is_io_when_nothing_makes_the_class() {
    let quiet = [
        "madeEach",
        "referencedEach",
        "markedEach",
        "namedEach",
        "halfwayEach",
        "Queried.plainEach",
    ];
    check("IoCallInLoop", "Branches", &quiet, &["unmadeEach"]);
    assert!(reported("IoCallInLoop", "Remembered.knownEach"), "{:?}", rows());
}

/// The lambdas and method references that implement an interface count next to its classes (#5823): a helper that runs
/// one does I/O only when all of them do. A lambda or reference that hands the work on to an object this view does not
/// know (`logged`, `adapted`, `handled`) says nothing, and a stand-in for a page does not hide a paging loop.
#[test]
fn a_lambda_without_io_is_not_blamed_for_a_class_of_its_interface() {
    check(
        "IoCallInLoop",
        "Callbacks",
        &["printEach", "printEachByReference", "drainPages"],
        &["askEach"],
    );
}

const LEAVING: [&str; 12] = [
    "found",
    "thrown",
    "broken",
    "eitherWay",
    "innerSwitch",
    "innerLoop",
    "rethrown",
    "caughtThenReturned",
    "inCase",
    "nestedReturn",
    "nestedLabel",
    "finallyBeforeReturn",
];
const GOING_ON: [&str; 14] = [
    "everyNote",
    "continued",
    "sometimesContinued",
    "sometimesReturned",
    "asked",
    "caughtAndGoesOn",
    "caughtAndContinued",
    "fallsThrough",
    "brokenSwitch",
    "inFinally",
    "nestedBreak",
    "nestedContinue",
    "perGroup",
    "finallyAfterContinue",
];

/// A query in a branch that always returns, throws or breaks out of every loop runs once, however many items there
/// are (#5831). Still reported: a `continue` on the way, a `catch` that goes on, a `break` out of the inner loop only,
/// and a loop in a callback that runs per item.
#[test]
fn io_in_a_branch_that_leaves_the_loop_is_not_per_item() {
    for method in LEAVING {
        assert!(
            !reported("IoCallInLoop", &format!("Leaving.{method}")),
            "{method}: {:?}",
            rows()
        );
    }
    for method in GOING_ON {
        assert!(
            reported("IoCallInLoop", &format!("Leaving.{method}")),
            "{method}: {:?}",
            rows()
        );
    }
}

/// A lazy relation read only for the item a loop looks for is one query, not one per item (#5831).
#[test]
fn a_relation_read_in_a_branch_that_leaves_the_loop_is_not_per_item() {
    check("LazyRelationInLoop", "Shelves", &["notesOfOne"], &["notesOfAll"]);
}

/// A part of a list in a map, in a parameter object or in an earlier step of the query's chain is one query per part. A
/// single item in the same places, a slice of one, a size or an item of the part, a map the query does not get, a part
/// per item of an outer loop, a query per item of a part, slices that start one item apart and a list filled from
/// everything still are calls per item.
#[test]
fn a_part_inside_what_the_query_is_given_is_batched() {
    let held = [
        "sliceInMap",
        "partInMap",
        "partInFilledMap",
        "partInSource",
        "partAddedToSource",
        "partInEntries",
    ];
    let other = [
        "partInStep",
        "sliceInEarlyStep",
        "partInLambda",
        "sliceToItsEnd",
        "partCopiedByHand",
    ];
    let quiet = [held.as_slice(), &other].concat();
    let single = [
        "idInMap",
        "idInListInMap",
        "idInStep",
        "idInLambda",
        "singleSliceInMap",
        "sizeInMap",
        "firstInMap",
    ];
    let windows = ["sliceOfOneToItsEnd", "overlappingSlices", "allIdsPerOwner"];
    let loud = [
        single.as_slice(),
        &["partNotUsed", "eachOwnerPart", "eachIdOfPart"],
        &windows,
    ]
    .concat();
    check("IoCallInLoop", "Parts", &quiet, &loud);
}

/// Kotlin inlines `forEach` and `map`: a chunk in a map, and a list mapped or filtered from the whole chunk, are one
/// query per chunk. An item of the chunk, a query per item of it, a list of one item and a list mapped from everything
/// still are calls per item.
#[test]
fn a_chunk_in_an_inlined_kotlin_callback_is_batched() {
    let changed = [
        "changedPerChunk",
        "changedInMap",
        "forChanged",
        "forChangedInMap",
        "filteredPerChunk",
    ];
    let quiet = [changed.as_slice(), &["mapPerChunk"]].concat();
    let loud = [
        "firstOfChunk",
        "eachOfChunk",
        "listOfOne",
        "listOfOneInMap",
        "listPerItem",
        "oneIdMapped",
    ];
    check("IoCallInLoop", "ChunkParts", &quiet, &loud);
}

/// A part taken by its index, sent from a full buffer, rebuilt from the part, cut at `page * size` or held in an
/// array is one part, and so are the rows the query of a part found. One item of any of these, a list that belongs
/// to each item, a slice of one and a query inside the loop that fills the list still count.
#[test]
fn every_form_of_a_part_is_batched() {
    let quiet = [
        "byIndex",
        "partByReference",
        "fullBuffer",
        "listFromPart",
        "setFromPart",
        "sliceByPage",
    ];
    let quiet = quiet
        .into_iter()
        .chain(["sliceByPageInLocals", "startMovesToEnd", "arrayPartInLambda"]);
    let quiet: Vec<&str> = quiet.chain(["arrayPartInLoop", "rowsOfPart"]).collect();
    let loud = [
        "itemOfIndexedPart",
        "listOfIndexedItem",
        "bufferOfOneItem",
        "queryWhileFilling",
    ];
    let loud = loud
        .into_iter()
        .chain(["listOfEachCustomer", "sliceOfOnePerPage", "sliceTimesOne"]);
    let loud = loud.chain([
        "oneItemOfEachPage",
        "startMovesByOne",
        "itemOfArrayPart",
        "eachRowOfPart",
    ]);
    let loud: Vec<&str> = loud.chain(["rowsOfEachItem"]).collect();
    check("IoCallInLoop", "PartForms", &quiet, &loud);
}

/// A buffer sent in every pass that adds to it holds no part, also behind a test of whether it has an item (#6577).
#[test]
fn a_buffer_sent_on_every_pass_is_not_batched() {
    let quiet = [
        "bufferSentUnlessLast",
        "bufferSkippedByContinue",
        "partAddedEachPass",
        "bufferSentPerGroup",
    ];
    let quiet = quiet.into_iter().chain(["bufferOfFailuresSentFull", "partPutEachPass"]);
    let quiet: Vec<&str> = quiet.collect();
    let loud = [
        "bufferSentEveryPass",
        "bufferSentAtOne",
        "bufferSentAboveZero",
        "bufferSentWhenNotEmpty",
    ];
    let loud: Vec<&str> = loud
        .into_iter()
        .chain(["bufferSentPastASkip", "bufferInNestedLoopSentEveryPass"])
        .chain(["bufferSentAtOneInWhile", "bufferSentAfterEmptyContinue"])
        .collect();
    check("IoCallInLoop", "PartForms", &quiet, &loud);
}

/// One row that happens to be Iterable or a map is no part, and neither is a page whose width the code does not show.
#[test]
fn a_row_or_a_page_of_unknown_width_is_not_a_part() {
    let loud = [
        "rowsOfEachPath",
        "rowsOfEachTree",
        "rowsOfEachMap",
        "listFilledFromEachMap",
    ];
    let loud: Vec<&str> = loud.into_iter().chain(["pagesOfUnknownWidth"]).collect();
    check("IoCallInLoop", "PartShapes", &["rowsOfPartInALambda"], &loud);
}

/// A walk over counted pages is one query per page. A page of one row or of unknown width, a number that also picks
/// an item, a count the loop moves and a walk repeated per item still count, and so does a worker with another exit.
#[test]
fn a_walk_over_counted_pages_and_a_stop_check_in_a_worker_are_not_per_item() {
    let quiet = [
        "pagesUpToAKnownCount",
        "pagesOfAConstantSize",
        "pageHeldInALocal",
        "pageRaisedOnASizedRequest",
    ];
    let loud = [
        "onePerPage",
        "sizeNotShown",
        "numberAlsoPicksAnOwner",
        "numberAlsoPicksThroughALocal",
    ];
    let loud = loud
        .into_iter()
        .chain(["anotherOwnerEachPass", "pagesOfEachOwner", "countMovedByTheLoop"]);
    let loud: Vec<&str> = loud.collect();
    check("IoCallInLoop", "CountedLoops.CountedPages", &quiet, &loud);
    for worker in ["WorkerStops", "WorkerBreaks", "WorkerInterrupted"] {
        check("IoCallInLoop", &format!("CountedLoops.{worker}"), &["run"], &[]);
    }
    for worker in ["WorkerWithAnotherExit", "WorkerExitingOnAResult"] {
        check("IoCallInLoop", &format!("CountedLoops.{worker}"), &[], &["run"]);
    }
    check("IoCallInLoop", "CountedLoops.NotAWorker", &[], &["drain"]);
    let changed = [
        "filterChangedInPlace",
        "fieldWrittenByAHelper",
        "anotherRepositoryEachPass",
    ];
    let changed = changed
        .into_iter()
        .chain(["anotherRepositoryThroughALocal", "ownerMovedByTheHeader"]);
    let changed: Vec<&str> = changed.chain(["samePagePerOwner", "samePageWhileOwnersLast"]).collect();
    check("IoCallInLoop", "CountedLoops.ChangedPages", &[], &changed);
}
