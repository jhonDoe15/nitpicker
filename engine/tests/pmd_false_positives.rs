//! The suppressions the Java preset adds to PMD rules that reported code with nothing to change (#3790 #3806 #3816
//! #3820 #3840 #3847 #3861 #3868 #3869 #3873 #3881 #3883 #4060 #4061 #4067 #4520). Each fixture under
//! `tests/fixtures/pmd-false-positives` holds the shapes that are no longer reported next to the ones that still are;
//! PMD 7.16.0 with the same ruleset reports the same rows, except where a suppression asks an engine fact
//! (`nitpicker:inMemoryLock`), which PMD reads as false. The suppressions are read from the ruleset a Java run sends,
//! since the rule lists under `tests/rules` keep the queries the port parity fixtures were recorded with.
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

static RUNS: AtomicUsize = AtomicUsize::new(0);

fn manifest() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

/// The `violationSuppressXPath` the preset's main-and-test or test ruleset gives the PMD rule `name`, if it gives
/// one. A rule the preset runs as PMD ships it has none.
fn suppression(name: &str) -> Option<String> {
    let reference = regex::Regex::new(&format!(
        r#"(?s)<rule ref="category/java/[a-z]+\.xml/{name}"(?:\s[^>]*[^/])?>(.*?)</rule>"#
    ))
    .expect("pattern");
    let body = ["pmd-ruleset.xml", "pmd-test-ruleset.xml"].iter().find_map(|file| {
        let ruleset = std::fs::read_to_string(manifest().join("../languages/java/gradle").join(file)).expect("ruleset");
        reference.captures(&ruleset).map(|found| found[1].to_string())
    })?;
    let written = regex::Regex::new(
        r#"(?s)name="violationSuppressXPath"\s*(?:value="([^"]*)"|>\s*<value><!\[CDATA\[(.*?)\]\]></value>)"#,
    )
    .expect("pattern");
    let found = written.captures(&body)?;
    let query = match (found.get(1), found.get(2)) {
        (Some(value), _) => value
            .as_str()
            .replace("&quot;", "\"")
            .replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&amp;", "&"),
        (_, Some(query)) => query.as_str().to_string(),
        _ => unreachable!(),
    };
    assert!(
        !query.trim().is_empty() && !query.contains("<rule"),
        "suppression of {name} misread: {query}"
    );
    Some(query)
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
    if let Some(query) = suppression(name) {
        rule["suppress"] = serde_json::Value::String(query);
    }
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
    assert!(
        output.status.success(),
        "engine failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_dir_all(&dir);
    let mut found: Vec<String> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .map(|finding| {
            assert_eq!(finding["rule"], name, "unexpected row {finding}");
            let file = Path::new(finding["file"].as_str().expect("file"))
                .file_name()
                .expect("name")
                .to_string_lossy()
                .to_string();
            format!("{file}:{}", finding["line"])
        })
        .collect();
    found.sort();
    found
}

#[test]
fn annotated_containers_in_an_interface_are_not_constants() {
    assert_eq!(
        lines("container-constants", "ConstantsInInterface"),
        ["Containers.java:10", "Containers.java:8"]
    );
}

#[test]
fn an_overriding_test_may_keep_its_visibility() {
    assert_eq!(
        lines("overriding-tests", "JUnit5TestShouldBePackagePrivate"),
        ["SubTests.java:9"]
    );
}

#[test]
fn a_to_array_test_may_pass_a_sized_array() {
    assert_eq!(
        lines("to-array-contract", "OptimizableToArrayCall"),
        ["SetTest.java:14", "SetTest.java:18"]
    );
}

#[test]
fn loose_coupling_reports_jdk_collections_only() {
    assert_eq!(
        lines("loose-coupling", "LooseCoupling"),
        ["Lc.java:15", "Lc.java:16", "Lc.java:17", "Lc.java:18"]
    );
}

#[test]
fn proper_class_loader_only_in_container_code_and_not_in_identity_checks() {
    assert_eq!(lines("class-loader", "UseProperClassLoader"), ["Web.java:3"]);
}

#[test]
fn unused_formal_parameter_skips_overridable_no_op_hooks() {
    let expected = [
        "Hooks.java:20",
        "Hooks.java:22",
        "Hooks.java:25",
        "Hooks.java:27",
        "Hooks.java:33",
    ];
    assert_eq!(lines("hooks", "UnusedFormalParameter"), expected);
}

#[test]
fn unused_formal_parameter_reads_the_constructor_a_container_calls() {
    assert_eq!(
        lines("injected", "UnusedFormalParameter"),
        ["Handlers.java:10", "Handlers.java:26"]
    );
}

#[test]
fn unused_local_variable_skips_try_with_resources_variables() {
    assert_eq!(
        lines("resources", "UnusedLocalVariable"),
        ["Res.java:11", "Res.java:12"]
    );
}

#[test]
fn string_appends_reported_only_when_repeated_in_a_loop() {
    assert_eq!(
        lines("appends", "UseStringBufferForStringAppends"),
        [
            "Once.java:20",
            "Once.java:25",
            "Once.java:30",
            "Sb.java:12",
            "Sb.java:18"
        ]
    );
}

#[test]
fn try_with_resources_only_for_a_local_closed_unconditionally() {
    let expected = [
        "Twr.java:27",
        "Twr.java:31",
        "Twr.java:35",
        "Twr.java:38",
        "Twr.java:42",
    ];
    assert_eq!(lines("finally-closes", "UseTryWithResources"), expected);
}

#[test]
fn literals_in_if_condition_compares_allowed_values_as_numbers() {
    assert_eq!(
        lines("literals", "AvoidLiteralsInIfCondition"),
        ["Lits.java:6", "Lits.java:7", "Lits.java:8"]
    );
}

#[test]
fn unused_assignment_keeps_field_writes_around_a_call() {
    assert_eq!(
        lines("field-writes", "UnusedAssignment"),
        ["Job.java:17", "Job.java:25", "Job.java:35"]
    );
}

#[test]
fn octal_values_allow_permission_modes() {
    let expected = [
        "Modes.java:10",
        "Modes.java:11",
        "Modes.java:13",
        "Modes.java:14",
        "Modes.java:9",
    ];
    assert_eq!(lines("octal", "AvoidUsingOctalValues"), expected);
}

#[test]
fn guard_log_statement_allows_a_java_util_logging_array_of_plain_values() {
    assert_eq!(
        lines("jul-arrays", "GuardLogStatement"),
        ["Jul.java:10", "Jul.java:11", "Jul.java:12"]
    );
}

#[test]
fn constructor_calls_skip_gradle_managed_getters() {
    let expected = [
        "Gradle.java:18",
        "Gradle.java:24",
        "Gradle.java:34",
        "Gradle.java:35",
        "Gradle.java:42",
    ];
    assert_eq!(
        lines("gradle-constructors", "ConstructorCallsOverridableMethod"),
        expected
    );
}

#[test]
fn empty_collection_not_asked_of_a_nullable_method() {
    assert_eq!(
        lines("nullable-returns", "ReturnEmptyCollectionRatherThanNull"),
        ["Ret.java:10", "Ret.java:11", "Ret.java:9"]
    );
}

#[test]
fn non_thread_safe_singleton_skips_lazy_immutable_values() {
    let expected = [
        "Lazy.java:119",
        "Lazy.java:130",
        "Lazy.java:137",
        "Lazy.java:145",
        "Lazy.java:153",
        "Lazy.java:54",
        "Lazy.java:61",
        "Lazy.java:68",
        "Lazy.java:75",
        "Lazy.java:83",
        "Lazy.java:90",
        "Lazy.java:97",
        "Settings.java:30",
        "Settings.java:37",
        "Settings.java:44",
    ];
    assert_eq!(lines("lazy-values", "NonThreadSafeSingleton"), expected);
}

/// A synchronized method that only touches the class's own fields in memory, guarded by the same lock everywhere in the
/// class, is not reported (#4060, `nitpicker:inMemoryLock`; the fixture marks them safe). Still reported: I/O,
/// half-locked and escaping state, arrays, blocking queues, state a lambda started in the constructor changes,
/// inherited and foreign fields, helpers called on another instance or resolved to an inherited overload, lambdas run
/// later, nested types and look-alike class locks, and a lookup or a joined string that may run the `equals`, `hashCode`
/// or `toString` of a value whose type does not say whose they are (#4437).
#[test]
fn a_synchronized_method_guarding_only_its_own_memory_is_not_reported() {
    let expected = [
        "Breaker.java:100",
        "Breaker.java:104",
        "Breaker.java:108",
        "Breaker.java:120",
        "Breaker.java:124",
        "Breaker.java:128",
        "Breaker.java:154",
        "Breaker.java:58",
        "Breaker.java:64",
        "Breaker.java:68",
        "Breaker.java:76",
        "Breaker.java:80",
        "Breaker.java:84",
        "Breaker.java:92",
        "TallyClock.java:14",
        "TallyClock.java:4",
        "TallyHeir.java:2",
        "TallyLater.java:14",
        "TallyLater.java:18",
        "TallyLater.java:34",
        "TallyLater.java:38",
        "TallyLater.java:42",
        "TallyLeak.java:19",
        "TallyLeak.java:23",
        "TallyLeak.java:27",
        "TallyLeak.java:31",
        "TallyLeak.java:35",
        "TallyLeak.java:39",
        "TallyLeak.java:43",
        "TallyLeak.java:47",
        "TallyLeak.java:51",
        "TallyLeak.java:55",
        "TallyLeak.java:59",
        "TallyNested.java:22",
        "TallyNested.java:47",
        "TallyQueue.java:12",
        "TallyQueue.java:8",
        "TallyReach.java:10",
        "TallyReach.java:19",
        "TallyReach.java:33",
        "TallyReach.java:6",
        "TallyStarted.java:14",
        "TallyStarted.java:18",
        "TallyValues.java:103",
        "TallyValues.java:107",
        "TallyValues.java:111",
        "TallyValues.java:115",
        "TallyValues.java:119",
        "TallyValues.java:123",
        "TallyValues.java:127",
        "TallyValues.java:131",
        "TallyValues.java:135",
        "TallyValues.java:139",
        "TallyValues.java:177",
        "TallyValues.java:181",
        "TallyValues.java:95",
        "TallyValues.java:99",
    ];
    assert_eq!(lines("synchronized", "AvoidSynchronizedAtMethodLevel"), expected);
}

/// A volatile double-checked lazy initialisation, and a block that only touches the class's own fields in memory under
/// the lock that guards them everywhere, are not reported (#4061; the fixture marks them safe). Still reported:
/// replaced, shared, shadowed or look-alike locks, half-locked state, fields reset, filled or touched after a lazy
/// init, inherited and foreign fields, and I/O.
#[test]
fn a_synchronized_block_guarding_only_its_own_memory_is_not_reported() {
    let expected = [
        "Breaker.java:159",
        "Caches.java:105",
        "Caches.java:115",
        "Caches.java:121",
        "Caches.java:127",
        "Caches.java:134",
        "Caches.java:140",
        "Caches.java:152",
        "Caches.java:163",
        "Caches.java:173",
        "Caches.java:179",
        "Caches.java:185",
        "Caches.java:191",
        "Caches.java:197",
        "Caches.java:222",
        "Caches.java:99",
        "Lazies.java:110",
        "Lazies.java:126",
        "Lazies.java:138",
        "Lazies.java:151",
        "Lazies.java:163",
        "Lazies.java:182",
        "Lazies.java:53",
        "Lazies.java:64",
        "Lazies.java:76",
        "Lazies.java:87",
        "Lazies.java:98",
        "TallyClock.java:19",
        "TallyClock.java:9",
        "TallyHeir.java:7",
        "TallyLater.java:23",
        "TallyLater.java:29",
        "TallyLazy.java:10",
        "TallyLeak.java:64",
        "TallyNested.java:12",
        "TallyNested.java:27",
        "TallyNested.java:33",
        "TallyReach.java:24",
        "TallyShadow.java:13",
        "TallyShadow.java:19",
        "TallyShadow.java:7",
    ];
    assert_eq!(lines("synchronized", "AvoidSynchronizedStatement"), expected);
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
        106, 116, 121, 135, 145, 150, 156, 168, 175, 175, 184, 184, 191, 198, 203, 212, 222, 234, 255, 261, 271, 282,
        289, 299, 310, 52, 67, 77, 84, 96,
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

#[test]
fn result_set_navigation_must_be_checked_by_the_assertion_itself() {
    let expected = [
        "Described.java:10",
        "Rows.java:13",
        "Rows.java:14",
        "Rows.java:15",
        "Rows.java:16",
        "Rows.java:17",
    ];
    assert_eq!(lines("result-set", "CheckResultSet"), expected);
}

#[test]
fn library_checks_need_a_condition_or_a_throwing_matcher() {
    let expected: Vec<String> = [31, 35, 39, 44, 48]
        .iter()
        .map(|line| format!("HeldTest.java:{line}"))
        .chain(
            [34, 38, 42, 46, 50, 62, 66, 70, 78]
                .iter()
                .map(|line| format!("LibraryTest.java:{line}")),
        )
        .collect();
    assert_eq!(lines("library-checks", "UnitTestShouldIncludeAssert"), expected);
}

/// A catch-all that logs the exception in a `@Scheduled` or message-listener method is not reported (#4135). Still
/// reported: a boundary catch-all that drops the exception, a request handler's, and an ordinary method's.
#[test]
fn generic_catch_at_a_scheduler_or_listener_boundary_that_logs_is_not_reported() {
    assert_eq!(
        lines("boundaries", "AvoidCatchingGenericException"),
        ["Ticks.java:34", "Ticks.java:43", "Ticks.java:52"]
    );
}

/// A `catch (Throwable)` in a health probe that returns the throwable in its status, or hands it to the status
/// builder, is not reported (#4142). Still reported: a probe that drops the throwable, one that answers UP with it, and
/// a catch outside a probe.
#[test]
fn throwable_caught_by_a_health_probe_into_its_status_is_not_reported() {
    assert_eq!(
        lines("probes", "AvoidCatchingThrowable"),
        ["Probes.java:27", "Probes.java:48", "Probes.java:63"]
    );
}

/// A support class in test sources is not a test class without tests (#4206): an abstract base, a
/// `@TestConfiguration`, and a concrete base another test extends. A concrete test-named class with no tests and no
/// subclass is still reported.
#[test]
fn string_appends_that_may_run_again_are_still_reported() {
    let expected = [
        "Loops.java:15",
        "Loops.java:23",
        "Loops.java:53",
        "Loops.java:62",
        "Loops.java:72",
    ];
    assert_eq!(lines("appends-once", "UseStringBufferForStringAppends"), expected);
}

#[test]
fn test_class_without_test_cases_skips_support_classes() {
    assert_eq!(
        lines("support-classes", "TestClassWithoutTestCases"),
        ["EmptiedTest.java:3"]
    );
}

/// Under Lombok's `@Builder.Default` the initializer is the builder's default and is not reported (#4207); the same
/// initializer without the annotation still is.
#[test]
fn redundant_field_initializer_skips_builder_defaults() {
    assert_eq!(
        lines("builder-defaults", "RedundantFieldInitializer"),
        ["Options.java:12", "Options.java:16"]
    );
}

#[test]
fn varargs_array_holding_only_null_is_kept() {
    assert_eq!(
        lines("varargs-null", "UnnecessaryVarargsArrayCreation"),
        ["Calls.java:6", "Calls.java:7", "Calls.java:8"]
    );
}

#[test]
fn guard_log_statement_allows_getter_chains_but_not_rendering() {
    let expected = [13, 14, 15, 16, 17, 18, 19, 20, 21].map(|line| format!("Guards.java:{line}"));
    let mut expected = expected.to_vec();
    expected.sort();
    assert_eq!(lines("guard-getters", "GuardLogStatement"), expected);
}

#[test]
fn close_resource_accepts_springs_close_helpers_only_in_a_finally() {
    assert_eq!(
        lines("close-spring-helper", "CloseResource"),
        ["Helpers.java:17", "Own.java:8"]
    );
}

/// A comparison with `this` and the `==` shortcut before a value test of the same two variables are deliberate
/// identity comparisons (#4279). The same shortcut behind any other condition is still reported. On a class that has
/// no `equals`, nor a subtype in the sources with one, `==` and `equals` agree. An interface whose implementation has
/// or inherits one, a class with its own or an unread superclass, a JDK type, a record and an unbounded
/// type variable are still reported.
#[test]
fn compare_objects_with_equals_skips_deliberate_identity() {
    let mut reported: Vec<String> = (16..=24).map(|line| format!("Item.java:{line}")).collect();
    reported.extend([10, 11, 12, 13, 14, 16, 17, 18].map(|line| format!("Tree.java:{line}")));
    assert_eq!(lines("identity", "CompareObjectsWithEquals"), reported);
}
