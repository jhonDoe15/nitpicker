use std::path::Path;
use std::process::Command;

// Runs one rule on a fixture directory and returns the raw findings of the legacy report.
fn findings_of(rule: &str, fixture: &str) -> Vec<serde_json::Value> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let name = format!("nitpicker-engine-own-fp-{rule}-{fixture}-{}.json", std::process::id());
    let out = std::env::temp_dir().join(name);
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["--format", "legacy"])
        .arg(root.join("fixtures").join("own-rule-fp").join(fixture))
        .args(["--rules", "_XPath", "--out"])
        .arg(&out)
        .arg("--xpath-rules")
        .arg(root.join("rules").join("all.json"))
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
    let mut lines: Vec<u64> =
        findings_of(rule, fixture).iter().map(|finding| finding["line"].as_u64().expect("line")).collect();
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
    assert_eq!(lines_of("CatchOnlyLogsOrReturnsDefault", "catch-recovery"), [40, 50, 60]);
}

/// A factory call without arguments, a one-argument setter and a client lifecycle or accessor call on a variable whose
/// type name ends in `Dao`, `Client` or `Connection` are not database or network calls; a lookup, a custom write and a
/// create call that takes the item still are.
#[test]
fn factories_setters_and_accessors_in_a_loop_are_not_io_calls() {
    assert_eq!(lines_of("IoCallInLoop", "loop-io"), [33, 34, 35]);
}

/// A value after a manual backslash escape (`"\\" + separator`) is escaped and is not reported; a separator from a
/// parameter and a value after an escaped backslash pair still are, and so is a whole pattern held in a variable named
/// `regex`, which the message sends to `Pattern.compile`.
#[test]
fn a_manually_escaped_value_is_not_reported() {
    assert_eq!(lines_of("UnquotedRegexValue", "regex-values"), [13, 13, 21, 25]);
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

/// A limit of 1 or 2 whose result is only tested with `isEmpty()`, `size()` or `findAny().isPresent()` (also when
/// `setMaxResults` is its own statement), a `setMaxResults(2)` whose `size() > 1` check throws or returns before a row
/// is read, and an SQL `limit` whose rows are only counted are not reported. The first row of a filter that is not
/// unique (also on the id together with another column), a query that is also read in another way, an `anyMatch` over
/// the rows, a size check that only logs, a size check that is not about a second row and offset paging still are.
#[test]
fn existence_checks_and_counts_need_no_order() {
    assert_eq!(lines_of("UnorderedQuery", "queries"), [30, 50, 56, 62, 70, 70, 75, 80, 86, 92, 102, 111, 115, 121]);
}

/// An in list declared as a `Set` of an enum type, returned by a method of a same-file type whose overloads all return
/// one, a constant of another class in the file, an unchanged list mapped from a `setMaxResults` page and a parameter of
/// a private method that every caller in the file chunks or caps from above (a `size()` check that throws or returns,
/// or a call inside `size() <= N`) are not reported. A list from an unknown call, an enum method that returns ids, a
/// same-named method on another receiver, a public or method-referenced method, a caller that checks another list,
/// checks only for emptiness or only logs, any `not in` list, a list filled in a loop, a page expanded with `flatMap`
/// and a page list that gets more elements still are.
#[test]
fn constant_paged_and_caller_bounded_in_lists_are_not_reported() {
    assert_eq!(
        lines_of("UnboundedQueryArray", "in-lists"),
        [100, 112, 117, 122, 130, 137, 142, 153, 165, 173, 178, 185, 196, 207, 217, 228, 247]
    );
}

/// An entity mapped to a database system schema is only read by the application and needs no `@Version`; an entity in
/// an application schema, or whose table only shares a system schema's name, is still reported.
#[test]
fn system_schema_entities_need_no_version() {
    assert_eq!(locations_of("JpaVersion", "versions"), ["Ledger.java:7", "Shipment.java:7"]);
}
