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

/// A local that the method provably does not own is not reported (#4054), on conditions read from the position of
/// the code: while never reassigned, a Mockito `mock` (qualified, or under a single-static import of it; also from a
/// sealed, unique helper of a top-level class with no supertypes), a `get` on a holder field the method otherwise only
/// reads or a reflective lookup, a field read, a named process-wide accessor, a self-returning chain on a parameter,
/// and a JDK wrapper that holds nothing but its delegate over the method's own try resource or a caller's stream; one
/// stored by `put`, `add` or `set` on a holder the method otherwise only reads, or wrapped by such a JDK wrapper assigned
/// to a field, in the statement right after its single-declarator declaration; one closed by the first statement of
/// the `finally` of the try right after it, through the class's closing helper or a timer's `observeDuration()`. The
/// real shapes beside them in `Owners.java` stay reported, and so does every local in `Leaks.java` and `Spills.java`
/// (but `cycle`, which only checks that the engine finishes): each is the nearest real leak to one of those shapes.
/// Every top-level local of `Strays.java`, `Shadows.java` and `Starred.java` stays reported too: a store under a
/// condition, in a catch or undone in `finally`, a value taken from a holder and then removed, a close in a nested try
/// or after a statement that can throw, a store or close next to a reassignment or after a second declarator, a
/// same-named local in an anonymous class or lambda, a call Java binds to an enclosing class, a supertype, an interface
/// default or another static import, a qualified helper that does not close, a spy over a real stream, a project's own
/// factory getter, a constructor that only reads the stream, and a wrapper with a resource of its own or a constructor
/// that can throw.
#[test]
fn close_resource_skips_only_locals_the_method_provably_does_not_own() {
    let leaks = [
        100, 101, 124, 125, 130, 133, 138, 139, 145, 152, 156, 164, 181, 182, 192, 70, 71, 72, 77, 78, 79, 82, 83, 85,
        91, 93, 99,
    ];
    let owners = [103, 105, 111, 132, 162, 176, 177, 178, 179, 186, 195, 211, 64, 69, 82];
    let shadows = [21, 37, 54, 63, 88];
    let spills = [102, 109, 114, 124, 126, 132, 143, 144, 42, 50, 59, 76, 91, 98];
    let starred = [10];
    let strays = [
        106, 116, 121, 135, 145, 150, 156, 168, 175, 175, 184, 184, 191, 198, 203, 212, 222, 234, 255, 261, 271, 282, 289,
        299, 310, 52, 67, 77, 84, 96,
    ];
    let expected: Vec<String> = leaks
        .iter()
        .map(|line| format!("Leaks.java:{line}"))
        .chain(owners.iter().map(|line| format!("Owners.java:{line}")))
        .chain(shadows.iter().map(|line| format!("Shadows.java:{line}")))
        .chain(spills.iter().map(|line| format!("Spills.java:{line}")))
        .chain(starred.iter().map(|line| format!("Starred.java:{line}")))
        .chain(strays.iter().map(|line| format!("Strays.java:{line}")))
        .collect();
    assert_eq!(lines("close-resource", "CloseResource"), expected);
}
