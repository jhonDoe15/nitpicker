use std::path::Path;
use std::process::Command;

fn lines_of(rule: &str, fixture: &str) -> Vec<u64> {
    let rules = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("rules").join("all.json");
    lines_with(rule, fixture, &rules)
}

/// Runs one rule of `rules` over a fixture and returns the reported lines, sorted.
fn lines_with(rule: &str, fixture: &str, rules: &Path) -> Vec<u64> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    // Tests run in parallel and may run the same rule and fixture under different rules files.
    let tag = rules.file_stem().and_then(|stem| stem.to_str()).unwrap_or("rules");
    let name = format!("nitpicker-engine-own-fp-{rule}-{fixture}-{tag}-{}.json", std::process::id());
    let out = std::env::temp_dir().join(name);
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["--format", "legacy"])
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
    let findings = report["findings"].as_array().expect("findings");
    let mut lines: Vec<u64> = findings.iter().map(|finding| finding["line"].as_u64().expect("line")).collect();
    lines.sort_unstable();
    lines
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

/// A connection from a borrowed factory, a stream handed to a closing sink and a closeable built from a byte array (with
/// an int offset and length) are not reported (#4083). A client passed to a constructor whose object is returned or
/// stored in a field still is: neither proves the object keeps the client or that anyone closes it. So are a factory
/// call, a constructor kept in a local or used inline, a stream a constructor reads and drops (`Manifest`), a sink name
/// the class redeclares, a stream passed to a plain helper, a closeable built from a byte array and a file, and
/// sockets built from a port.
#[test]
fn inline_resources_bound_sunk_or_in_memory_are_not_reported() {
    let expected = [44, 44, 50, 57, 57, 58, 59, 59, 63, 63, 64, 65, 65, 70, 70, 72, 76, 83, 90, 90, 94, 98];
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
    *factories = serde_json::Value::String(format!("{},play.db.DB#getConnection", factories.as_str().expect("list")));
    let path = std::env::temp_dir().join(format!("nitpicker-own-fp-borrowed-{}.json", std::process::id()));
    std::fs::write(&path, serde_json::Value::Array(rules).to_string()).expect("write rules");
    let configured = lines_with("UnclosedInlineResource", "inline-resources", &path);
    let _ = std::fs::remove_file(&path);
    let shipped = lines_of("UnclosedInlineResource", "inline-resources");
    assert_eq!(shipped.iter().filter(|line| !configured.contains(line)).collect::<Vec<_>>(), [&76]);
}
