//! Rules that ask the Java context facts (`src/java/context`, the `nitpicker:` XPath functions) instead of keeping their
//! own lists (#4357). Each fixture under `tests/fixtures/context-facts` holds the shapes a fact clears next to their
//! true-positive twins. The queries are read from the rule files under `languages/java/gradle/rulesets`, which a Java
//! run sends.
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

static RUNS: AtomicUsize = AtomicUsize::new(0);

fn manifest() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn rule_file(name: &str) -> Option<PathBuf> {
    let root = manifest().join("../languages/java/gradle/rulesets");
    let mut pending = vec![root];
    while let Some(dir) = pending.pop() {
        for entry in std::fs::read_dir(&dir).expect("rulesets").flatten() {
            let path = entry.path();
            if path.is_dir() {
                pending.push(path);
            } else if path
                .file_name()
                .is_some_and(|file| file.to_string_lossy() == format!("{name}.xml"))
            {
                return Some(path);
            }
        }
    }
    None
}

/// The rule's own text: its rule file under `rulesets`, or its element in a ruleset under `rules`.
fn rule_text(name: &str) -> String {
    if let Some(path) = rule_file(name) {
        return std::fs::read_to_string(path).expect("rule file");
    }
    let element = regex::Regex::new(&format!(r#"(?s)<rule name="{name}"\s.*?</rule>"#)).expect("pattern");
    let rules = manifest().join("../languages/java/gradle/rules");
    std::fs::read_dir(rules)
        .expect("rules")
        .flatten()
        .filter_map(|entry| std::fs::read_to_string(entry.path()).ok())
        .find_map(|text| element.find(&text).map(|found| found.as_str().to_string()))
        .unwrap_or_else(|| panic!("no rule {name}"))
}

/// The rule as a Java run sends it: its query, message and property defaults from its rule file.
fn rule(name: &str) -> serde_json::Value {
    let text = rule_text(name);
    let query = regex::Regex::new(r#"(?s)name="xpath"\s*>\s*<value><!\[CDATA\[(.*?)\]\]></value>"#).expect("pattern");
    let xpath = query.captures(&text).unwrap_or_else(|| panic!("no query in {name}"))[1].to_string();
    let property = regex::Regex::new(r#"<property name="(\w+)" type="(\w+)" value="([^"]*)""#).expect("pattern");
    let properties: serde_json::Map<String, serde_json::Value> = property
        .captures_iter(&text)
        .map(|found| {
            (
                found[1].to_string(),
                serde_json::json!({"type": &found[2], "value": &found[3]}),
            )
        })
        .collect();
    serde_json::json!({"name": name, "xpath": xpath, "message": name, "properties": properties})
}

/// A rule that marks lines the context facts clear for a tool outside the engine, as a Java run sends it.
fn mark_rule(name: &str) -> serde_json::Value {
    let file = manifest().join("../languages/java/builds/rulesets/engine/marks/context-marks.json");
    let marks: Vec<serde_json::Value> =
        serde_json::from_str(&std::fs::read_to_string(file).expect("marks")).expect("json");
    let mark = marks
        .into_iter()
        .find(|mark| mark["name"] == name)
        .unwrap_or_else(|| panic!("no mark {name}"));
    serde_json::json!({"name": name, "xpath": mark["xpath"], "message": name, "properties": {}})
}

/// The lines `name` reports in the fixture folder `fixture`, as `File.java:line`.
fn lines(fixture: &str, name: &str) -> Vec<String> {
    lines_of(fixture, name, rule(name))
}

fn lines_of(fixture: &str, name: &str, rule: serde_json::Value) -> Vec<String> {
    lines_against(fixture, name, rule, &[])
}

/// Like `lines_of`, with the compiled stubs of the effects fixtures as the class path.
fn lines_with_classpath(fixture: &str, name: &str, rule: serde_json::Value) -> Vec<String> {
    let stubs = manifest().join("tests/fixtures/effects/classes/stubs");
    lines_against(fixture, name, rule, &["--classpath", stubs.to_str().expect("path")])
}

fn lines_against(fixture: &str, name: &str, rule: serde_json::Value, more: &[&str]) -> Vec<String> {
    let run = RUNS.fetch_add(1, Ordering::Relaxed);
    let dir: PathBuf = std::env::temp_dir().join(format!("nitpicker-context-facts-{}-{run}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp dir");
    let (out, rules) = (dir.join("out.json"), dir.join("rules.json"));
    std::fs::write(&rules, serde_json::Value::Array(vec![rule]).to_string()).expect("write rules");
    let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(manifest().join("tests/fixtures/context-facts").join(fixture))
        .args(["--rules", "_XPath", "--out"])
        .arg(&out)
        .arg("--xpath-rules")
        .arg(&rules)
        .args(more)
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
    let mut found: Vec<(String, u64)> = report["findings"]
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
            (file, finding["line"].as_u64().expect("line"))
        })
        .collect();
    found.sort();
    found.into_iter().map(|(file, line)| format!("{file}:{line}")).collect()
}

/// A field the container injects (`@Value`, `@Autowired`, `@Inject`) and no code writes is not reported (#4150); an
/// injected field that a public setter also writes still is.
#[test]
fn spring_immutable_beans_leaves_injected_fields_alone() {
    assert_eq!(lines("bean-injected", "SpringImmutableBeans"), ["Injected.java:14"]);
}

/// A field written only by set-up code that runs once before the bean is published (`@PostConstruct`,
/// `afterPropertiesSet`) is not reported (#4141). Still reported: a field also written by a `@Scheduled` refresh or a
/// runtime method, and one only constructors write, which can be `final`.
#[test]
fn spring_immutable_beans_leaves_lifecycle_writes_alone() {
    assert_eq!(
        lines("bean-lifecycle", "SpringImmutableBeans"),
        ["Lifecycle.java:13", "Lifecycle.java:14", "Lifecycle.java:15"]
    );
}

/// A write of the field's name through another receiver, or in a method that also declares a local of that name, is a
/// write at no known moment, so the field is still reported; a field only set-up code writes is not.
#[test]
fn spring_immutable_beans_counts_writes_it_cannot_place() {
    assert_eq!(
        lines("bean-receivers", "SpringImmutableBeans"),
        ["Receivers.java:8", "Receivers.java:9"]
    );
}

/// A field of a `@ConfigurationProperties` class that only its setters write is bound once at start-up and is not
/// reported (#4122); a bound field that another method of the class resets still is.
#[test]
fn spring_immutable_beans_leaves_bound_properties_alone() {
    assert_eq!(lines("bean-properties", "SpringImmutableBeans"), ["Properties.java:10"]);
}

#[test]
fn spring_immutable_beans_leaves_fields_tests_set_reflectively_alone() {
    assert_eq!(
        lines("bean-test-writes", "SpringImmutableBeans"),
        ["Sender.java:9", "Sender.java:10"]
    );
}

/// A private field a test source sets by name with a reflective write cannot be `final` (#4244). Still reported: the
/// fields no test writes.
#[test]
fn field_can_be_final_leaves_fields_tests_set_reflectively_alone() {
    assert_eq!(
        lines("field-test-writes", "FieldCanBeFinal"),
        ["Pricing.java:7", "Pricing.java:9"]
    );
}

/// A real clock read that only fills a fixture or is read back unchanged does not make a test depend on when it runs
/// (#4277). Still reported: a read an assertion compares with what the subject computed, directly or through a
/// variable.
#[test]
fn real_clock_in_test_reports_only_compared_reads() {
    assert_eq!(
        lines("clock-fillers", "RealClockInTest"),
        [
            "ClockTest.java:26",
            "ClockTest.java:30",
            "ClockTest.java:36",
            "ClockTest.java:43"
        ]
    );
}

/// A `volatile` bean field every write of which is a plain store is a visible concurrency choice and is not reported
/// (#4132). Still reported: a `volatile` field updated with `++`, from its own value or check-then-set outside a lock,
/// and a non-final atomic, which can be `final`.
#[test]
fn spring_immutable_beans_leaves_plain_volatile_stores_alone() {
    assert_eq!(
        lines("bean-volatile", "SpringImmutableBeans"),
        ["Limits.java:9", "Limits.java:10", "Limits.java:11", "Limits.java:12"]
    );
}

/// A bean made anew for each use, request, session, step or job is not shared between callers, so its fields may
/// change. `SpringBeanCollectionState` leaves the same classes alone. A scope the project defines itself is left alone
/// too. Still reported: every way to say singleton, and a `static` field of a bean of any scope.
#[test]
fn spring_immutable_beans_leaves_beans_that_are_not_shared_alone() {
    let shared = [12, 20, 28, 36, 44, 52].map(|line| format!("Shared.java:{line}"));
    assert_eq!(lines("bean-scopes", "SpringImmutableBeans"), shared);
}

/// The application scope is one bean for the whole application, so it is shared like a singleton.
#[test]
fn spring_immutable_beans_reports_application_scoped_beans() {
    let shared = [10, 18].map(|line| format!("Application.java:{line}"));
    assert_eq!(lines("bean-scope-application", "SpringImmutableBeans"), shared);
}

/// Both rules about state in beans share one reading of the scope: naming only the proxy mode or the singleton
/// constant still means one shared bean.
#[test]
fn spring_bean_collection_state_reads_the_scope_like_immutable_beans() {
    assert_eq!(
        lines("bean-scope-collections", "SpringBeanCollectionState"),
        ["Scoped.java:14", "Scoped.java:22"]
    );
}

/// A plain collection of a bean filled only by set-up code is not reported (#4233): an `@Autowired` method, a lambda a
/// set-up method runs at once, a private helper only `@PostConstruct` calls, an `ApplicationReadyEvent` listener.
/// Still reported: a collection a public method can change after start-up, and one a lambda set-up code hands to an
/// executor changes.
#[test]
fn spring_bean_collection_state_leaves_set_up_writes_alone() {
    assert_eq!(
        lines("bean-collections", "SpringBeanCollectionState"),
        ["Handlers.java:19", "Handlers.java:20"]
    );
}

/// A client built in `@PostConstruct`, `afterPropertiesSet` or a private helper only they call is built once and is
/// not reported (#4252); a client built in a per-call method still is.
#[test]
fn spring_http_client_per_call_leaves_set_up_builds_alone() {
    assert_eq!(lines("http-clients", "SpringHttpClientPerCall"), ["Clients.java:29"]);
}

/// Building a client in `@PostConstruct` opens no connection and is not reported (#4167). Still reported: a request
/// through the client just built, a query in a private helper only `@PostConstruct` calls, and one in the method a
/// `@Bean(initMethod)` names, on the bean it returns, also when returned through a chain of variables or written with
/// its outer classes or package (#4612). Not on a class that only the bean's constructor takes, or that has the same
/// simple name under another outer class or in another package (#4463). Work handed to an executor does not run in the
/// callback, and runtime methods are not the callback.
#[test]
fn spring_no_post_construct_io_leaves_client_builds_alone() {
    let loader = [15, 89, 103, 129, 196, 237, 289, 301].map(|line| format!("Loader.java:{line}"));
    let startup = [26, 32].map(|line| format!("Startup.java:{line}"));
    let expected: Vec<String> = loader.into_iter().chain(startup).collect();
    assert_eq!(lines("post-construct-io", "SpringNoPostConstructIo"), expected);
}

/// Enumerating every bean of a type in a start-up hook wires an extension point and is not service-locator use
/// (#4175). Still reported: a class that also looks up a single bean, and one that enumerates beans at runtime.
#[test]
fn spring_no_service_locator_leaves_start_up_enumeration_alone() {
    assert_eq!(
        lines("service-locator", "SpringNoServiceLocator"),
        ["Registrar.java:30", "Registrar.java:49"]
    );
}

/// An `InterruptedException` handler that restores the interrupt flag is a shutdown signal, and its log call is not
/// reported for leaving the exception out (#4176). Still reported: a handler that neither restores nor rethrows, and
/// other exception types, a multi-catch included.
#[test]
fn catch_log_without_exception_leaves_restored_interrupts_alone() {
    assert_eq!(
        lines("interrupts", "CatchLogWithoutException"),
        ["Worker.java:23", "Worker.java:32", "Worker.java:42"]
    );
}

/// A worker's loop that runs until it is told to stop (`true`, a boolean field, `isShutdown()`, `isInterrupted()`) is
/// the worker's life, in `run()` or in a lambda handed to an executor or thread (#4113). Still reported: a loop over the
/// batch the worker took, the same loop in a method no worker runs, and a loop that leaves on what it read.
#[test]
fn io_call_in_loop_leaves_worker_polling_loops_alone() {
    assert_eq!(
        lines("poll-loops", "IoCallInLoop"),
        [
            "Workers.java:45",
            "Workers.java:53",
            "Workers.java:60",
            "Workers.java:70"
        ]
    );
}

/// A private helper counts as set-up code only when set-up code is all that calls it: a call through another receiver
/// or a method reference handed to a scheduler is a call at no known moment. A stream step's lambda runs at set-up only
/// when a terminal call of the same chain pulls it through there.
#[test]
fn spring_bean_collection_state_places_helpers_and_stream_steps() {
    assert_eq!(
        lines("bean-helpers", "SpringBeanCollectionState"),
        ["Helpers.java:12", "Helpers.java:13"]
    );
}

/// A get-then-set on an atomic in a hook that runs once, on one thread, when the application has started (a runner, a
/// Play plugin's start hooks, a private helper only they call) is not reported (#4059). Still reported: the same check
/// in a per-request method, in `@PostConstruct` (a scoped bean runs it once per instance) and in a lambda a thread
/// runs.
#[test]
fn atomic_get_then_set_leaves_start_up_hooks_alone() {
    assert_eq!(
        lines("atomic-startup", "AtomicGetThenSet"),
        ["Reloader.java:34", "Reloader.java:58", "Reloader.java:66"]
    );
}

/// A private static collection that only class initialisation (a static initializer, or a private helper only it calls)
/// or a start-up hook fills, and that every other use only reads, is not reported (#4066). Still reported: one a
/// runtime method fills, one filled lazily on a request path, one handed to another method, and a public one.
#[test]
fn mutable_static_collection_leaves_start_up_fills_alone() {
    assert_eq!(
        lines("static-fills", "MutableStaticCollection"),
        ["Lists.java:15", "Lists.java:16", "Lists.java:17", "Lists.java:52"]
    );
}

/// A thread started once, in a start-up hook (`Lifecycle.start`, a runner), is marked so its forbidden-apis
/// `new-thread` finding is dropped (#4073); a thread started per event is not.
#[test]
fn a_thread_started_at_start_up_is_marked() {
    let name = "NitpickerMarkStartUpThread";
    assert_eq!(
        lines_of("thread-marks", name, mark_rule(name)),
        ["Workers.java:20", "Workers.java:48"]
    );
}

/// A sleep that paces a worker's polling loop, waits in a shutdown drain loop, or backs off in a retry loop of at most
/// ten attempts, in its `catch`, is marked so its forbidden-apis `thread-sleep` finding is dropped (#4074). Not marked:
/// a sleep in a helper or a loop not known to be a worker's, a retry loop of more attempts, one under a lock or a
/// `ReentrantLock`, one on a request path and a sleep used to wait for other work.
#[test]
fn a_pacing_or_backoff_sleep_is_marked() {
    let name = "NitpickerMarkPacedSleep";
    let expected = [
        "Workers.java:64",
        "Workers.java:92",
        "Workers.java:106",
        "Workers.java:155",
        "Workers.java:197",
    ];
    assert_eq!(lines_of("thread-marks", name, mark_rule(name)), expected);
}

/// An `Optional` the container fills is how Spring injects a bean that may be missing, and is not reported (#4186): the
/// parameter of a stereotype class's only constructor, of an `@Autowired` constructor, of a `@Bean` method, and an
/// `@Autowired` field. Still reported: a plain method's parameter, a field no one injects, and the parameters of a
/// class with no stereotype or of a bean class with two constructors, which the container does not pick on its own.
#[test]
fn optional_as_field_or_parameter_leaves_injection_points_alone() {
    let expected = [
        "Wiring.java:13",
        "Wiring.java:16",
        "Wiring.java:23",
        "Wiring.java:35",
        "Wiring.java:42",
    ];
    assert_eq!(lines("injection-points", "OptionalAsFieldOrParameter"), expected);
}

/// A library's `@AutoConfiguration` that scans only its own package or packages below it is a packaging choice and
/// is not reported (#4164). Still reported: a scan that reaches a parent or sibling package, one that names
/// `basePackageClasses` or a package through a constant, and any `@ComponentScan` of an application's `@Configuration`.
#[test]
fn spring_no_component_scan_leaves_library_auto_configuration_alone() {
    let expected = [
        "AppConfig.java:7",
        "LibAutoConfig.java:22",
        "LibAutoConfig.java:27",
        "LibAutoConfig.java:32",
        "LibAutoConfig.java:37",
        "LibAutoConfig.java:42",
    ];
    assert_eq!(lines("component-scans", "SpringNoComponentScan"), expected);
}

/// The `contextLoads` test, whose only test method has an empty body, checks that the context starts and is not
/// reported (#4187); a `@SpringBootTest` whose tests do work without using the context still is.
#[test]
fn spring_unused_context_leaves_context_loads_alone() {
    assert_eq!(lines("context-loads", "SpringUnusedContext"), ["AppTest.java:14"]);
}

/// A copy on the way out of a loop (returned, or followed by a `break` of that loop) is made at most once (#4155).
/// Still reported: a copy on every pass, before a `continue` or a `switch`'s own `break`, and per stream element.
#[test]
fn loop_invariant_copy_leaves_copies_on_the_way_out_alone() {
    assert_eq!(
        lines("leaving-copies", "LoopInvariantCopy"),
        [
            "Copies.java:27",
            "Copies.java:34",
            "Copies.java:44",
            "Copies.java:54",
            "Copies.java:62",
            "Copies.java:72",
            "Copies.java:81",
            "Copies.java:93"
        ]
    );
}

/// A loop over an enum's constants, or over a list whose size was asserted, always runs (#4114); a loop over a
/// `values()` of anything else still may not.
#[test]
fn assertion_in_control_flow_knows_loops_that_run() {
    assert_eq!(lines("constant-loops", "AssertionInControlFlow"), ["KindsTest.java:39"]);
}

/// `nitpicker:callKind()` for a JDK type, a library type and a type of the sources (#4524): a kind for I/O, `none` for a
/// covered type's factory or builder call, and nothing for a project type.
#[test]
fn call_kind_answers_for_jdk_and_library_callees() {
    let query = |kind: &str| {
        let xpath = format!("//MethodCall[ancestor::ForeachStatement][nitpicker:callKind() = '{kind}']");
        let rule = serde_json::json!({"name": "CallKind", "xpath": xpath, "message": "CallKind", "properties": {}});
        lines_with_classpath("call-kinds", "CallKind", rule)
    };
    assert_eq!(query("remote"), ["Calls.java:21"]);
    assert_eq!(query("database"), ["Calls.java:27", "Calls.java:33", "Calls.java:52"]);
    assert_eq!(query("none"), ["Calls.java:15"]);
}

/// A factory or builder call on a type the kind table covers is not a database or HTTP call in a loop, whatever the
/// type is named; a type the table does not know keeps the answer of its name.
#[test]
fn io_call_in_loop_asks_the_kind_table_about_library_callees() {
    let found = lines_with_classpath("call-kinds", "IoCallInLoop", rule("IoCallInLoop"));
    assert_eq!(
        found,
        [
            "Calls.java:21",
            "Calls.java:27",
            "Calls.java:33",
            "Calls.java:45",
            "Calls.java:51"
        ]
    );
}

/// A query in a branch that always returns, throws or breaks out of every loop runs once (#5831). Still reported: a
/// `continue` on the way, a `catch` or a `finally` that goes on, a `break` out of the inner loop or the `switch` only,
/// and a loop in a callback that runs per item.
#[test]
fn io_call_in_loop_leaves_branches_that_leave_the_loop_alone() {
    let source = std::fs::read_to_string(manifest().join("tests/fixtures/context-facts/leaving-loops/Leaving.java"))
        .expect("source");
    let first_going_on = source
        .lines()
        .position(|line| line.contains("Note everyNote("))
        .expect("method");
    let queries = source
        .lines()
        .enumerate()
        .filter(|(at, line)| *at > first_going_on && line.contains("notes.findById("));
    let expected: Vec<String> = queries.map(|(at, _)| format!("Leaving.java:{}", at + 1)).collect();
    assert_eq!(expected.len(), 15);
    assert_eq!(lines("leaving-loops", "IoCallInLoop"), expected);
}

#[test]
fn lookups_in_a_branch_that_leaves_the_loop_run_once() {
    assert_eq!(lines("leaving-lookups", "ConstantLookupInLoop"), ["Lookups.java:18"]);
    assert_eq!(lines("leaving-lookups", "RegexCompiledInLoop"), ["Lookups.java:33"]);
    assert_eq!(lines("leaving-lookups", "LinearLookupInLoop"), ["Lookups.java:48"]);
}
