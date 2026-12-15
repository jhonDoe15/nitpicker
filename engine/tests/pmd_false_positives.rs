//! The suppressions the Java preset adds to PMD rules that reported code with nothing to change (#3790 #3806 #3816
//! #3820 #3840 #3847 #3861 #3868 #3869 #3873 #3881 #3883). Each fixture under `tests/fixtures/pmd-false-positives`
//! holds the shapes that are no longer reported next to the ones that still are; PMD 7.16.0 with the same
//! ruleset reports the same rows. The suppressions are read from the ruleset a Java run sends, since the rule lists
//! under `tests/rules` keep the queries the port parity fixtures were recorded with.
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

static RUNS: AtomicUsize = AtomicUsize::new(0);

fn manifest() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

/// The `violationSuppressXPath` the preset ruleset gives the PMD rule `name`.
fn suppression(name: &str) -> String {
    let ruleset = std::fs::read_to_string(manifest().join("../languages/java/gradle/pmd-ruleset.xml")).expect("ruleset");
    let reference = regex::Regex::new(&format!(r#"(?s)<rule ref="category/java/[a-z]+\.xml/{name}"(?:\s[^>]*[^/])?>(.*?)</rule>"#)).expect("pattern");
    let body = reference.captures(&ruleset).unwrap_or_else(|| panic!("no reference to {name}"))[1].to_string();
    let written = regex::Regex::new(r#"(?s)name="violationSuppressXPath"\s*(?:value="([^"]*)"|>\s*<value><!\[CDATA\[(.*?)\]\]></value>)"#).expect("pattern");
    let found = written.captures(&body).unwrap_or_else(|| panic!("no suppression for {name}"));
    let query = match (found.get(1), found.get(2)) {
        (Some(value), _) => value.as_str().replace("&quot;", "\"").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&"),
        (_, Some(query)) => query.as_str().to_string(),
        _ => unreachable!(),
    };
    assert!(!query.trim().is_empty() && !query.contains("<rule"), "suppression of {name} misread: {query}");
    query
}

fn rule(name: &str) -> serde_json::Value {
    let mut rule = ["tests/rules/coded.json", "tests/rules/all.json"]
        .iter()
        .flat_map(|file| {
            let text = std::fs::read_to_string(manifest().join(file)).expect("rules");
            serde_json::from_str::<Vec<serde_json::Value>>(&text).expect("json")
        })
        .find(|rule| rule["name"] == name)
        .unwrap_or_else(|| panic!("no rule {name}"));
    rule["suppress"] = serde_json::Value::String(suppression(name));
    rule
}

/// The lines `name` reports in the fixture folder `fixture`, as `File.java:line`.
fn lines(fixture: &str, name: &str) -> Vec<String> {
    let run = RUNS.fetch_add(1, Ordering::Relaxed);
    let dir: PathBuf = std::env::temp_dir().join(format!("nitpicker-pmd-fp-{}-{run}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp dir");
    let (out, rules) = (dir.join("out.json"), dir.join("rules.json"));
    std::fs::write(&rules, serde_json::Value::Array(vec![rule(name)]).to_string()).expect("write rules");
    let sources = manifest().join("tests/fixtures/pmd-false-positives").join(fixture);
    let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&sources)
        .args(["--rules", "_XPath", "--out"])
        .arg(&out)
        .arg("--xpath-rules")
        .arg(&rules)
        .output()
        .expect("run nitpicker-engine");
    assert!(output.status.success(), "engine failed: {}", String::from_utf8_lossy(&output.stderr));
    let report: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_dir_all(&dir);
    let mut found: Vec<String> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .map(|finding| {
            assert_eq!(finding["rule"], name, "unexpected row {finding}");
            let file = Path::new(finding["file"].as_str().expect("file")).file_name().expect("name").to_string_lossy().to_string();
            format!("{file}:{}", finding["line"])
        })
        .collect();
    found.sort();
    found
}

#[test]
fn loose_coupling_reports_jdk_collections_only() {
    assert_eq!(lines("loose-coupling", "LooseCoupling"), ["Lc.java:14", "Lc.java:15", "Lc.java:16", "Lc.java:17"]);
}

#[test]
fn proper_class_loader_only_in_container_code_and_not_in_identity_checks() {
    assert_eq!(lines("class-loader", "UseProperClassLoader"), ["Web.java:3"]);
}

#[test]
fn unused_formal_parameter_skips_overridable_no_op_hooks() {
    let expected = ["Hooks.java:20", "Hooks.java:22", "Hooks.java:25", "Hooks.java:27", "Hooks.java:33"];
    assert_eq!(lines("hooks", "UnusedFormalParameter"), expected);
}

#[test]
fn unused_local_variable_skips_try_with_resources_variables() {
    assert_eq!(lines("resources", "UnusedLocalVariable"), ["Res.java:11", "Res.java:12"]);
}

#[test]
fn string_appends_reported_only_when_repeated_in_a_loop() {
    assert_eq!(lines("appends", "UseStringBufferForStringAppends"), ["Sb.java:12", "Sb.java:18"]);
}

#[test]
fn try_with_resources_only_for_a_local_closed_unconditionally() {
    let expected = ["Twr.java:27", "Twr.java:31", "Twr.java:35", "Twr.java:38", "Twr.java:42"];
    assert_eq!(lines("finally-closes", "UseTryWithResources"), expected);
}

#[test]
fn literals_in_if_condition_compares_allowed_values_as_numbers() {
    assert_eq!(lines("literals", "AvoidLiteralsInIfCondition"), ["Lits.java:6", "Lits.java:7", "Lits.java:8"]);
}

#[test]
fn unused_assignment_keeps_field_writes_around_a_call() {
    assert_eq!(lines("field-writes", "UnusedAssignment"), ["Job.java:17", "Job.java:25", "Job.java:35"]);
}

#[test]
fn octal_values_allow_permission_modes() {
    let expected = ["Modes.java:10", "Modes.java:11", "Modes.java:13", "Modes.java:14", "Modes.java:9"];
    assert_eq!(lines("octal", "AvoidUsingOctalValues"), expected);
}

#[test]
fn guard_log_statement_allows_a_java_util_logging_array_of_plain_values() {
    assert_eq!(lines("jul-arrays", "GuardLogStatement"), ["Jul.java:10", "Jul.java:11", "Jul.java:12"]);
}

#[test]
fn constructor_calls_skip_gradle_managed_getters() {
    let expected = ["Gradle.java:18", "Gradle.java:24", "Gradle.java:34", "Gradle.java:35", "Gradle.java:42"];
    assert_eq!(lines("gradle-constructors", "ConstructorCallsOverridableMethod"), expected);
}

#[test]
fn empty_collection_not_asked_of_a_nullable_method() {
    assert_eq!(lines("nullable-returns", "ReturnEmptyCollectionRatherThanNull"), ["Ret.java:10", "Ret.java:11", "Ret.java:9"]);
}

/// A synchronized method in a closed-world class (top-level, no nested type, lambda or method reference, no field
/// reached through another receiver, guarded fields that are values or JDK collections it made and keeps) whose
/// calls stay in memory and whose fields stay under its lock is a short critical section. Still reported: I/O
/// directly, through a helper or an injected function; an overridable method or inherited overload; a field another
/// method or helper changes without the lock, a package-private, inherited or static field under an instance lock;
/// and any class outside the closed world: a lambda run later, an inner class or nested enum, `other.f` or
/// `ClassName.f`, a getter returning the internal list, or a collection handed in through the constructor.
#[test]
fn synchronized_methods_reported_only_when_they_may_do_io() {
    let expected = [
        "Breaker.java:101",
        "Breaker.java:105",
        "Breaker.java:117",
        "Breaker.java:121",
        "Breaker.java:125",
        "Breaker.java:149",
        "Breaker.java:55",
        "Breaker.java:61",
        "Breaker.java:65",
        "Breaker.java:73",
        "Breaker.java:77",
        "Breaker.java:81",
        "Breaker.java:89",
        "Breaker.java:97",
        "TallyLater.java:14",
        "TallyLater.java:18",
        "TallyLater.java:34",
        "TallyLater.java:38",
        "TallyLater.java:42",
        "TallyLeak.java:13",
        "TallyLeak.java:17",
        "TallyLeak.java:21",
        "TallyNested.java:22",
        "TallyNested.java:47",
        "TallyReach.java:18",
        "TallyReach.java:5",
        "TallyReach.java:9",
    ];
    assert_eq!(lines("synchronized", "AvoidSynchronizedAtMethodLevel"), expected);
}

/// In the same closed world, a double-checked init of a private volatile field set only in its inner branch, with
/// nothing after the block, and an in-memory block whose lock and fields are used only under the same lock are
/// correct. Still reported: a double-checked init that is plain, non-private, static under `this`, changes, fills,
/// aliases or hands out the value, writes another field, is reset elsewhere or used after the block; a lock on a
/// non-final field, an enum, another class's `Class`, a local, or a field whose name a parameter also has; a
/// half-locked, package-private, inherited or doubly locked field; I/O; and any class outside the closed world.
#[test]
fn synchronized_blocks_reported_for_shared_or_replaced_locks_half_locked_state_and_io() {
    let expected = [
        "Breaker.java:154",
        "Caches.java:108",
        "Caches.java:114",
        "Caches.java:120",
        "Caches.java:127",
        "Caches.java:133",
        "Caches.java:145",
        "Caches.java:156",
        "Caches.java:166",
        "Caches.java:172",
        "Caches.java:178",
        "Caches.java:184",
        "Caches.java:190",
        "Caches.java:214",
        "Caches.java:92",
        "Caches.java:98",
        "Lazies.java:108",
        "Lazies.java:124",
        "Lazies.java:136",
        "Lazies.java:149",
        "Lazies.java:161",
        "Lazies.java:180",
        "Lazies.java:51",
        "Lazies.java:62",
        "Lazies.java:74",
        "Lazies.java:85",
        "Lazies.java:96",
        "TallyLater.java:23",
        "TallyLater.java:29",
        "TallyNested.java:12",
        "TallyNested.java:27",
        "TallyNested.java:33",
        "TallyReach.java:23",
        "TallyShadow.java:12",
        "TallyShadow.java:6",
    ];
    assert_eq!(lines("synchronized", "AvoidSynchronizedStatement"), expected);
}
