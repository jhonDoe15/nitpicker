use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

static RUNS: AtomicUsize = AtomicUsize::new(0);

// The rule list the preset ships, which most tests run.
fn shipped_rules() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("rules")
        .join("all.json")
}

// Runs one rule on a fixture directory and returns the raw findings of the legacy report.
fn findings_of(rule: &str, fixture: &str) -> Vec<serde_json::Value> {
    findings_with(rule, fixture, &shipped_rules())
}

/// Runs one rule of `rules` over a fixture and returns the raw findings of the legacy report.
fn findings_with(rule: &str, fixture: &str, rules: &Path) -> Vec<serde_json::Value> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    // Tests run in parallel and may run the same rule and fixture under different rules files.
    let tag = rules.file_stem().and_then(|stem| stem.to_str()).unwrap_or("rules");
    let run = RUNS.fetch_add(1, Ordering::Relaxed);
    let name = format!(
        "nitpicker-engine-own-fp-{rule}-{fixture}-{tag}-{}-{run}.json",
        std::process::id()
    );
    let out = std::env::temp_dir().join(name);
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(root.join("fixtures").join("own-rule-fp").join(fixture))
        .args(["--rules", "_XPath", "--out"])
        .arg(&out)
        .arg("--xpath-rules")
        .arg(rules)
        .arg("--xpath-only")
        .arg(rule)
        .status()
        .expect("engine runs");
    assert!(status.success());
    let text = std::fs::read_to_string(&out).expect("report");
    let report: serde_json::Value = serde_json::from_str(&text).expect("json");
    let _ = std::fs::remove_file(&out);
    report["findings"].as_array().expect("findings").clone()
}

fn lines_of(rule: &str, fixture: &str) -> Vec<u64> {
    lines_with(rule, fixture, &shipped_rules())
}

/// Runs one rule of `rules` over a fixture and returns the reported lines, sorted.
fn lines_with(rule: &str, fixture: &str, rules: &Path) -> Vec<u64> {
    let mut lines: Vec<u64> = findings_with(rule, fixture, rules)
        .iter()
        .map(|finding| finding["line"].as_u64().expect("line"))
        .collect();
    lines.sort_unstable();
    lines
}

// `File.java:line` per finding, for fixtures where several files report on the same line.
fn locations_of(rule: &str, fixture: &str) -> Vec<String> {
    let mut locations: Vec<String> = findings_of(rule, fixture)
        .iter()
        .map(|finding| {
            let file = finding["file"].as_str().expect("file");
            let name = Path::new(file).file_name().expect("file name").to_string_lossy();
            format!("{name}:{}", finding["line"].as_u64().expect("line"))
        })
        .collect();
    locations.sort_unstable();
    locations
}

/// `get()` guarded by `isPresent()` on a call result or a field chain, or by an earlier `&&` operand, or after an
/// early exit on `isEmpty()` of the same call, is not reported; an unguarded `get()`, a guard on another receiver, a
/// guard after the `get()`, a call with arguments and a call that moves on (`next()`) as the receiver still are.
#[test]
fn optional_get_accepts_guards_on_calls_fields_and_earlier_operands() {
    assert_eq!(lines_of("OptionalGet", "optional-get"), [36, 41, 46, 51, 57]);
}

/// A catch that calls a fallback or cleanup method, or ends the process through any `exit` or `halt` call, is real
/// handling and is not reported; a catch that only logs (also with a call inside the log arguments or through a
/// `log...` helper) and returns a default, directly or from a `...Default` method, is.
#[test]
fn a_catch_that_recovers_or_exits_is_not_reported() {
    assert_eq!(
        lines_of("CatchOnlyLogsOrReturnsDefault", "catch-recovery"),
        [40, 50, 60]
    );
}

/// A catch that records the failure (a listed failure sink, a field counter increment), parses (a JSON parse only
/// around a read) or only looks up with a default, is followed at once by an exiting null or empty check of the
/// `null`-initialised variable the `try` ends by assigning and the catch leaves alone, answers a positive check with
/// `false`, only cleans up (by receiver type), or falls back to the same call on another receiver is not reported
/// (#4046). The defects each one looks like still are: a parse or lookup that also writes, a JSON write, a broad catch
/// that answers `null` or an empty list (also through the null check), a local counter or a decrement, a missing file,
/// a check that only some callers make, that reads a reassigned variable or that a catch default makes dead, a `has...`
/// or `true` answer, a close that can flush or a business `cancel()`, cleanup after work, and an empty default or a
/// different call after the `try`.
#[test]
fn a_catch_whose_failure_is_handled_or_expected_is_not_reported() {
    assert_eq!(
        lines_of("CatchOnlyLogsOrReturnsDefault", "catch-shapes"),
        [64, 88, 125, 141, 171, 180, 197, 206, 223, 237]
    );
    assert_eq!(
        lines_of("CatchOnlyLogsOrReturnsDefault", "catch-twins"),
        [27, 39, 47, 56, 69, 86, 96, 110, 122, 139, 148]
    );
}

/// A catch whose only act besides logging is bumping a counter field of the class (and that returns nothing) is not
/// reported, nor is a `try` that only stops a meter or records a timing with no work. Still reported: a counter next to
/// a returned default or more work, a parameter or captured local of the field's name, a timer that runs work, and a
/// sentinel check whose branch answers with a stand-in instead of throwing.
#[test]
fn a_catch_that_only_counts_or_a_try_that_only_meters_is_not_reported() {
    assert_eq!(
        lines_of("CatchOnlyLogsOrReturnsDefault", "catch-counters"),
        [45, 54, 63, 73, 99, 116]
    );
}

/// A catch that sets a status or state field or setter to a failure constant records the failure, and a missing file is
/// an answer around a single open (#4046). Still reported: a success or `null` status, a local or differently named
/// target, an output file that cannot be created and a missing file that skips more work.
#[test]
fn a_catch_that_marks_a_failed_status_or_opens_a_missing_file_is_not_reported() {
    assert_eq!(
        lines_of("CatchOnlyLogsOrReturnsDefault", "catch-status"),
        [58, 67, 77, 86, 95, 105, 113]
    );
}

/// A catch of `InterruptedException` that cancels the work itself (`shutdownNow()` on an executor, `cancel(true)` on
/// a future, as its first act and leaving every loop), sits in a loop that stops on a volatile boolean or
/// `AtomicBoolean` field another method sets to the value that ends it, or ends the `run()` loop of a `Thread` subclass (loop inside
/// the `try`, or a catch that returns or breaks out of it) is not reported (#4069). Still reported: a shutdown wait
/// that only logs, a cancel inside a loop on the interrupt flag, loops on the interrupt flag, on a flag nobody sets,
/// on a volatile collaborator, on a plain field or on a local of the flag's name, `cancel(true)` on something not a
/// future, `get()` in a completion callback (this rule cannot match the parameter to its future), a request path, a
/// `Runnable`'s `run()` loop and a one-shot `run()` of a `Thread`.
#[test]
fn an_interrupt_catch_on_a_shutdown_path_or_a_flag_loop_is_not_reported() {
    assert_eq!(
        lines_of("SwallowedInterrupt", "interrupts"),
        [52, 72, 105, 115, 125, 135, 146, 159, 168, 179, 256, 268]
    );
}

/// A cancel counts only as the catch's first act after logging, on the future or executor the `try` waits on, with no
/// loop left running (none around it, a return, or a break out of the one loop). A flag loop is skipped only when
/// another method writes the value that ends it and the catch stays in the loop. Still reported: a cancel in a loop
/// that runs on or behind a guard, after other work or on another future; flags only ever written to keep looping; a
/// flag-loop catch that returns; and a `Thread`'s `run()` that goes on after its loop or has no loop.
#[test]
fn an_interrupt_catch_cancels_only_the_awaited_work_and_leaves_every_loop() {
    assert_eq!(
        lines_of("SwallowedInterrupt", "interrupt-cancels"),
        [60, 72, 83, 91, 102, 119, 129, 139, 149, 169, 188, 201]
    );
}

/// A factory call without arguments, a one-argument setter and a client lifecycle or accessor call on a variable whose
/// type name ends in `Dao`, `Client` or `Connection` are not database or network calls; a lookup, a custom write and a
/// create call that takes the item still are.
#[test]
fn factories_setters_and_accessors_in_a_loop_are_not_io_calls() {
    assert_eq!(lines_of("IoCallInLoop", "loop-io"), [33, 34, 35]);
}

/// Adding a row to a JDBC batch sends nothing, a batch sent every hundred rows is the advised form, and a query that
/// takes a whole slice or part (directly, through a variable, in a map or in an early step) runs once per part. A
/// batch sent for each row, a slice of one item, a query that ignores the part and a query per item of a part still
/// are calls per item.
#[test]
fn a_loop_that_works_in_batches_is_not_per_item() {
    assert_eq!(lines_of("IoCallInLoop", "chunk-loops"), [120, 128, 134, 142, 149, 156]);
}

/// The lines of a fixture that end in `// loud`.
fn marked_lines(file: &str) -> Vec<u64> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/own-rule-fp")
        .join(file);
    let text = std::fs::read_to_string(path).expect("fixture");
    text.lines()
        .zip(1..)
        .filter(|(line, _)| line.ends_with("// loud"))
        .map(|(_, number)| number)
        .collect()
}

/// The part may also be copied, streamed, assigned, put into a map or a parameter object, or added row by row to a
/// batch. Its size, one of its items, a slice of one, slices per item of an outer loop and a batch per order still are
/// calls per item.
#[test]
fn a_value_made_of_a_part_is_a_part_but_an_item_of_it_is_not() {
    assert_eq!(
        lines_of("IoCallInLoop", "chunk-loop-edges"),
        marked_lines("chunk-loop-edges/p/ChunkLoopEdges.java")
    );
}

/// A `subList` whose start is worked out anew from the item of the pass doesn't move along the list, so the query
/// runs per item. A start that comes from the counter, or from a list of starts, does move.
#[test]
fn a_start_worked_out_from_the_item_makes_no_part() {
    assert_eq!(
        lines_of("IoCallInLoop", "slice-starts"),
        marked_lines("slice-starts/p/SliceStarts.java")
    );
}

/// A built request can take no limit any more, so one kept in a variable is as open as one built in the call. A wait
/// with a limit on the answer, and a client whose requests all have a limit, are fine.
#[test]
fn an_http_wait_is_limited_on_the_request_or_on_the_answer() {
    let requests = ["Quotes.java:18", "Quotes.java:23", "Quotes.java:27", "Quotes.java:33"];
    let clients = [
        "Clients.java:34",
        "Clients.java:41",
        "Clients.java:46",
        "Clients.java:54",
    ];
    assert_eq!(
        locations_of("HttpWithoutTimeout", "http-limits"),
        [clients, requests].concat()
    );
}

/// `timeout` in the chain limits the wait of `block`, unless a later step starts more remote work.
#[test]
fn a_blocking_wait_is_limited_by_a_timeout_in_the_chain() {
    assert_eq!(
        lines_of("ReactorBlockWithoutTimeout", "block-limits"),
        [36, 40, 44, 51, 55]
    );
}

/// A value after a manual backslash escape (`"\\" + separator`) is escaped and is not reported; a separator from a
/// parameter and a value after an escaped backslash pair still are. A variable named as a regex or pattern holds one
/// on purpose and is not reported.
#[test]
fn a_manually_escaped_value_is_not_reported() {
    assert_eq!(lines_of("UnquotedRegexValue", "regex-values"), [21, 25]);
}

/// A class that only stores, compares or hands on a context or bean factory is not a service locator; a class that
/// looks beans up through it, or keeps it in a static field for others to read, is reported on the field, parameter
/// or `Aware` interface as before.
#[test]
fn a_held_context_without_bean_lookups_is_not_a_service_locator() {
    assert_eq!(lines_of("SpringNoServiceLocator", "spring"), [31, 43, 44, 50, 55]);
}

/// A method-level `@RequestMapping` without `method` or with several methods accepts more verbs than the handler
/// needs, a state-changing handler then also answers GET, so every method-level `@RequestMapping` stays reported.
#[test]
fn every_method_level_request_mapping_is_reported() {
    assert_eq!(lines_of("SpringComposedMapping", "spring"), [10, 15, 20, 25, 30]);
}

/// A limit of 1 or 2 on a local query whose result is only tested with `isEmpty()`, `size()`, `stream().count()`,
/// `findAny().isPresent()` or `findFirst().isPresent()` (also when `setMaxResults` is its own statement), and an SQL
/// `limit` in literal query text with a single `select` whose rows are only counted are not reported. The first row
/// of a filter that is not unique (also on the id together with another column), a query that is also read in another
/// way, `anyMatch` or `findFirst().orElse` over the rows, a `size() > 1` check on two rows that does not throw right
/// after the query (it may not run on every path), a `limit` inside a subquery and offset paging still are.
#[test]
fn existence_checks_and_counts_need_no_order() {
    assert_eq!(
        lines_of("UnorderedQuery", "queries"),
        [
            30, 50, 56, 62, 70, 70, 75, 80, 86, 92, 102, 111, 115, 121, 130, 140, 156
        ]
    );
}

/// An `in` list whose query text is a literal written in the `createQuery` call with no `not` in it is not reported
/// when it binds a variable whose only declaration in scope is a `Set` of an enum type, or a static method of a
/// member type of the enclosing class whose methods of that name all return one. A list from an unknown call, an
/// enum method that returns ids, a qualified enum constant's method, a same-named method on another receiver, a
/// name declared twice in the method, every caller-capped parameter of a method that others can call, every list
/// taken from a page (also with a literal or constant size), query text held in a variable, any text with `not`, a
/// list filled in a loop and a page list that gets more elements still are.
#[test]
fn enum_set_in_lists_are_not_reported() {
    assert_eq!(
        locations_of("UnboundedQueryArray", "in-lists"),
        [
            "Bins.java:100",
            "Bins.java:112",
            "Bins.java:117",
            "Bins.java:122",
            "Bins.java:130",
            "Bins.java:137",
            "Bins.java:142",
            "Bins.java:153",
            "Bins.java:165",
            "Bins.java:173",
            "Bins.java:178",
            "Bins.java:185",
            "Bins.java:196",
            "Bins.java:207",
            "Bins.java:217",
            "Bins.java:228",
            "Bins.java:238",
            "Bins.java:247",
            "Bins.java:55",
            "Bins.java:77",
            "Bins.java:95",
            "Crates.java:107",
            "Crates.java:115",
            "Crates.java:123",
            "Crates.java:128",
            "Crates.java:30",
            "Crates.java:36",
            "Crates.java:44",
            "Crates.java:79",
            "Crates.java:91",
            "Crates.java:99",
            "Pallets.java:27",
            "Pallets.java:33",
            "Pallets.java:39",
            "Pallets.java:47",
            "Pallets.java:54",
            "Pallets.java:61",
            "Pallets.java:67",
            "Pallets.java:70",
            "Pallets.java:76",
            "Pallets.java:79"
        ]
    );
}

/// The inverse side of a `@OneToOne` (`mappedBy`) stays reported even when it says `fetch = FetchType.LAZY`, since LAZY
/// does nothing there without bytecode enhancement; an owning to-one with LAZY is not reported, one without it is.
#[test]
fn inverse_one_to_one_stays_reported_with_lazy() {
    assert_eq!(lines_of("JpaLazyFetching", "one-to-one"), [13, 15, 21]);
}

/// An entity mapped to a database system schema is only read by the application and needs no `@Version`; an entity in
/// an application schema, or whose table only shares a system schema's name, is still reported.
#[test]
fn system_schema_entities_need_no_version() {
    assert_eq!(
        locations_of("JpaVersion", "versions"),
        ["Ledger.java:7", "Shipment.java:7"]
    );
}

/// In a class that is an ORM type descriptor or a JPA attribute converter and names a legacy `java.sql` or `java.util`
/// date, the default zone is the contract of the dates it maps, so only the first default-zone read of the class is
/// reported. The same conversions in any other class, in an anonymous or local class inside a converter, and in a
/// converter between `java.time` and text are each reported (#4062).
#[test]
fn a_type_converter_is_reported_once_for_the_default_zone() {
    assert_eq!(
        lines_of("DefaultTimeZone", "zone-converters"),
        [16, 30, 40, 44, 50, 51, 55, 62, 66]
    );
}

/// A future whose wait is bounded by something the code shows is not reported: a timeout in the receiver chain
/// whose argument is a positive decimal number, or a duration string, written at the call site, followed only by
/// the stage that sends the request (directly or through a local assigned once), an earlier
/// `play.mvc.Controller.await` of the same local or parameter, declared once and never assigned, in an enclosing
/// block, and the future handed to its own `onRedeem` or `addListener` callback. Still reported: an async HTTP
/// client future, a disabled (`-1`) or zero timeout, also as `0x0`/`0b0`, a timeout through any name (a same-file
/// constant, a static import, an inherited or interface constant, a record component), a computed timeout, an
/// unbounded stage after the timeout, a JDK `HttpClient` future, an `await` of another future, of a getter result,
/// in a branch, after the `get()`, followed by a reassignment, of a field (replaced through `this.`, in another
/// method, or shadowed by a later local, a loop or a lambda parameter), or declared by the class, an enum or a
/// project base class, another future in a callback, a listener on a source that is not the future, a listener
/// parameter reassigned before the `get()`, a `whenComplete` value, a timeout only inside the submitted task, a
/// bounded local replaced later, a future from a loop lambda, a latch counted down by tasks and a nested wait on
/// the same pool.
#[test]
fn a_wait_bounded_by_a_visible_timeout_an_await_or_its_callback_is_not_reported() {
    assert_eq!(
        lines_of("UnboundedWait", "waits"),
        [
            8, 19, 21, 22, 25, 28, 29, 34, 42, 42, 51, 52, 57, 59, 64, 64, 68, 70, 76, 86, 96, 114, 118, 118, 124, 130,
            138, 146, 154, 158, 163, 171, 175, 179, 199, 210, 218, 222
        ]
    );
}

/// A connection from a borrowed factory, a stream handed to a closing sink and a closeable built from a byte array
/// (with an int offset and length) are not reported (#4083). Nor is a client of `handedOffTypes` passed to a
/// constructor whose object is returned or stored in a field: that object keeps it. A JDK resource passed the same way
/// still is, as are a factory call, a constructor kept in a local or used inline, a stream a constructor reads and
/// drops (`Manifest`), a sink name the class redeclares, a stream passed to a plain helper or a method, a closeable
/// built from a byte array and a file, and sockets built from a port.
#[test]
fn inline_resources_bound_sunk_or_in_memory_are_not_reported() {
    let expected = [
        50, 58, 63, 63, 64, 65, 65, 70, 70, 72, 76, 83, 90, 90, 94, 98, 107, 108, 109,
    ];
    assert_eq!(lines_of("UnclosedInlineResource", "inline-resources"), expected);
}

/// A project that names Play 1's `DB.getConnection` in `borrowedFactories` gets the bound connection let through; the
/// shipped default leaves it reported, because Play 2 returns a pooled connection under the same name.
#[test]
fn borrowed_factories_come_from_the_project() {
    let shipped = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/rules/all.json");
    let mut rules: Vec<serde_json::Value> =
        serde_json::from_str(&std::fs::read_to_string(shipped).expect("rules")).expect("json");
    rules.retain(|rule| rule["name"] == "UnclosedInlineResource");
    let factories = &mut rules[0]["properties"]["borrowedFactories"]["value"];
    *factories = serde_json::Value::String(format!(
        "{},play.db.DB#getConnection",
        factories.as_str().expect("list")
    ));
    let path = std::env::temp_dir().join(format!("nitpicker-own-fp-borrowed-{}.json", std::process::id()));
    std::fs::write(&path, serde_json::Value::Array(rules).to_string()).expect("write rules");
    let configured = lines_with("UnclosedInlineResource", "inline-resources", &path);
    let _ = std::fs::remove_file(&path);
    let shipped = lines_of("UnclosedInlineResource", "inline-resources");
    assert_eq!(
        shipped
            .iter()
            .filter(|line| !configured.contains(line))
            .collect::<Vec<_>>(),
        [&76]
    );
}

/// An AssertJ assertion chain is judged as a whole: one genuine exact link (`hasSize(2)`, `containsExactly`,
/// `isEqualTo` against a literal, constant, parameter or checked local) rescues weak links anywhere in the chain
/// (#4257). A weak value guard (`assertNotNull`, `isNotNull`, `isNotEmpty`, `size() > 0`, `notNullValue()`, etc.)
/// followed in the same test by an exact assertion on the same expression or a derived local is skipped (#4119).
/// Chains with only weak/descriptive links or relative equality against computed unchecked values, and guards followed
/// only by weak checks, message references, reassignments, conditional assertions or tautologies still report.
/// A field spelled with and without `this.` is one subject unless a local takes its name, and an `&&` or a self
/// comparison confirms a guard only through an operand that reads the subject exactly (#4342).
#[test]
fn weak_assertion_judges_whole_chains_and_skips_guarded_checks() {
    assert_eq!(
        locations_of("WeakAssertionInTest", "weak-assertions"),
        [
            "RescueGaps.java:42",
            "RescueGaps.java:48",
            "RescueGaps.java:52",
            "RescueGaps.java:58",
            "RescueGaps.java:61",
            "WeakChains.java:56",
            "WeakChains.java:57",
            "WeakChains.java:58",
            "WeakChains.java:59",
            "WeakChains.java:60",
            "WeakChains.java:61",
            "WeakChains.java:62",
            "WeakChains.java:63",
            "WeakChains.java:64",
            "WeakChains.java:65",
            "WeakChains.java:66",
            "WeakChains.java:67",
            "WeakChains.java:68",
            "WeakChains.java:69",
            "WeakChains.java:70",
            "WeakGuards.java:152",
            "WeakGuards.java:156",
            "WeakGuards.java:160",
            "WeakGuards.java:164",
            "WeakGuards.java:165",
            "WeakGuards.java:168",
            "WeakGuards.java:173",
            "WeakGuards.java:177",
            "WeakGuards.java:183",
            "WeakGuards.java:186",
            "WeakGuards.java:192",
            "WeakGuards.java:196",
            "WeakGuards.java:200",
            "WeakGuards.java:204",
            "WeakGuards.java:212",
            "WeakGuards.java:218",
            "WeakGuards.java:225",
            "WeakGuards.java:231",
            "WeakGuards.java:241",
            "WeakGuards.java:248",
            "WeakGuards.java:252",
            "WeakGuards.java:260",
            "WeakGuards.java:268",
            "WeakGuards.java:276",
            "WeakGuards.java:284",
            "WeakGuards.java:290",
        ]
    );
}

/// A close that calls an inherited stop method reaches the overridden hook that shuts the executor down, in the same
/// file or through an unseen superclass. A close that calls only a lifecycle-free helper that the file does not declare
/// (a static import, `log`), a close that calls `super.close()` on a superclass that never reaches the hook, a close
/// that calls nothing, and a hook no close reaches still report.
#[test]
fn a_close_that_reaches_an_overridden_stop_hook_is_not_reported() {
    assert_eq!(
        locations_of("TimerNotStoppedOnClose", "timer-stop-hooks"),
        [
            "ExternalWorker.java:13",
            "Plain.java:14",
            "Plain.java:8",
            "Workers.java:26",
            "Workers.java:32"
        ]
    );
}

/// Putting back a value saved from the same state, after the test redirected it, is not reported; the redirect is
/// (#4099). A value saved from other state or another property key, or with no redirect in between, is still reported.
#[test]
fn restoring_a_saved_value_is_not_reported_as_the_leak() {
    assert_eq!(
        lines_of("GlobalStateLeakInTest", "restores"),
        [15, 25, 26, 33, 35, 41, 42, 44, 45]
    );
}

/// MD5 or SHA-1 that only derives a cache, shard or name-based id is not reported (#4105). Still reported: the same
/// hash in a method that names a secret, and a method that does not say what the hash is for.
#[test]
fn a_hash_that_only_derives_a_stable_key_is_not_weak_crypto() {
    assert_eq!(lines_of("WeakHash", "weak-hash"), [20, 24, 28, 32, 37]);
}

#[test]
fn modifying_is_not_asked_of_derived_deletes() {
    assert_eq!(lines_of("SpringDataModifyingQuery", "modifying-derived"), [14, 18]);
}

#[test]
fn flush_is_kept_out_of_immediate_writes_and_native_reads() {
    assert_eq!(lines_of("SpringDataNoFlush", "no-flush"), [35, 39, 45, 50]);
}

#[test]
fn jooq_writes_through_the_transaction_configuration_are_transactional() {
    assert_eq!(
        lines_of("SpringMultiWriteWithoutTransaction", "jooq-transaction"),
        [27, 34, 41]
    );
}

#[test]
fn tri_state_skips_validated_and_defaulted_properties() {
    assert_eq!(
        lines_of("TriStateBoolean", "tri-state-validated"),
        [12, 15, 20, 24, 25, 33, 34]
    );
}

#[test]
fn a_handler_filling_the_model_it_is_given_is_not_reported() {
    assert_eq!(lines_of("ParameterMutation", "handler-model"), [16, 22, 27]);
}

#[test]
fn a_jvm_key_held_in_a_constant_is_not_a_configuration_read() {
    assert_eq!(
        lines_of("ConfigurationReadOutsideCompositionRoot", "jvm-key-constant"),
        [10, 15, 22, 27]
    );
}

#[test]
fn a_private_helper_reached_only_under_the_lock_is_not_reported() {
    assert_eq!(lines_of("InconsistentFieldLocking", "transitive-locks"), [31, 56]);
}

#[test]
fn a_wait_on_a_future_checked_as_done_is_not_reported() {
    assert_eq!(
        lines_of("UnboundedWait", "done-futures"),
        [27, 34, 43, 45, 50, 58, 65, 72, 83]
    );
}

#[test]
fn a_test_catch_that_only_rethrows_is_not_reported() {
    assert_eq!(lines_of("TryCatchInTest", "rethrowing-tests"), [17, 25, 36]);
}

#[test]
fn lists_whose_sizes_were_compared_first_may_be_paired() {
    assert_eq!(
        lines_of("FilteredPositionalPairing", "measured-pairs"),
        [28, 38, 46, 55, 64, 74, 83, 92, 102]
    );
}

#[test]
fn a_list_with_an_entry_for_each_of_the_other_may_be_paired_and_one_with_fewer_may_not() {
    assert_eq!(
        lines_of("FilteredPositionalPairing", "filled-pairs"),
        [301, 316, 332, 348, 364, 380, 396, 411, 427, 442, 458, 491, 503]
    );
}

#[test]
fn a_container_image_with_no_fixed_version_is_reported() {
    let mut expected = [5, 6, 8, 9, 12, 13, 14, 15, 17, 22]
        .map(|line| format!("Moving.java:{line}"))
        .to_vec();
    expected.sort_unstable();
    assert_eq!(locations_of("MovingImageInTest", "moving-image"), expected);
}

/// The same forms of a part for the source rule, and the shapes that only look like one.
#[test]
fn every_form_of_a_part_is_batched_in_source() {
    assert_eq!(
        lines_of("IoCallInLoop", "part-forms"),
        marked_lines("part-forms/p/PartForms.java")
    );
    assert_eq!(
        lines_of("IoCallInLoop", "part-shapes"),
        marked_lines("part-shapes/p/PartShapes.java")
    );
}
