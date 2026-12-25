//! The work each call of the fixture module leaves running, as the `_LeftoverWork` rows give it, each start next to
//! the shape that looks like one and is not. `fixtures/effects/classes/starts` is `fixtures/effects/src/starts`
//! compiled with `javac -g -proc:none --release 21` against `stubs`.
use serde_json::Value;
use std::path::Path;
use std::process::Command;
use std::sync::OnceLock;

fn run(folder: &str, debug: &[&str]) -> Vec<Value> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/effects/classes");
    let work = Path::new(env!("CARGO_TARGET_TMPDIR")).join(folder);
    std::fs::create_dir_all(&work).expect("work folder");
    let (input, output) = (work.join("input.txt"), work.join("effects.json"));
    let text = format!(
        "main {}\nclasspath {}\n",
        root.join("starts").display(),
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
        .args(debug)
        .output()
        .expect("engine runs");
    let report = std::fs::read_to_string(&output)
        .unwrap_or_else(|_| panic!("engine failed: {}", String::from_utf8_lossy(&run.stderr)));
    let report: Value = serde_json::from_str(&report).expect("json");
    let rows = report["violations"].as_array().expect("rows").iter();
    rows.filter(|row| row["rule"] == "_LeftoverWork").cloned().collect()
}

fn rows() -> &'static [Value] {
    static ROWS: OnceLock<Vec<Value>> = OnceLock::new();
    ROWS.get_or_init(|| run("effects-starts", &["--debug", "effects-starts"]))
}

/// `(via, executor, returned)` of each start the method's own call sites reach.
fn starts(method: &str) -> Vec<(String, String, bool)> {
    let at = rows().iter().filter(|row| row["method"] == method);
    let text = |row: &Value, key: &str| row[key].as_str().unwrap_or("").to_string();
    at.map(|row| (text(row, "via"), text(row, "executor"), row["returned"] == true))
        .collect()
}

fn one(method: &str, via: &str, executor: &str, returned: bool) {
    assert_eq!(
        starts(method),
        [(via.to_string(), executor.to_string(), returned)],
        "{method}: {:#?}",
        rows()
    );
}

#[test]
fn an_async_method_is_a_start_through_helpers_and_interfaces() {
    one("Service.register", "async", "default", false);
    one("Service.helper", "async", "default", false);
    one("Service.announce", "async", "default", false);
    let path = rows()
        .iter()
        .find(|row| row["method"] == "Service.register")
        .expect("row")["path"]
        .clone();
    assert_eq!(path, serde_json::json!(["Service.helper()", "Mailer.send()"]));
    assert!(rows().iter().all(|row| row["asyncEnabled"] == true));
}

#[test]
fn a_task_handed_to_another_thread_is_a_start() {
    one("Service.queue", "executor", "Service.pool", false);
    one("Service.stage", "stage", "Service.pool", false);
    one("Service.thread", "thread", "", false);
    let task = rows().iter().find(|row| row["method"] == "Service.stage").expect("row")["task"].clone();
    assert!(
        task.as_str()
            .is_some_and(|task| task.starts_with("p/Service.lambda$stage$")),
        "{task}"
    );
}

#[test]
fn a_published_event_starts_its_async_listener_and_what_the_others_start() {
    let mut found = starts("Service.publish");
    found.sort();
    let expected = [("async", "default"), ("listener", "default")];
    assert_eq!(
        found,
        expected.map(|(via, executor)| (via.to_string(), executor.to_string(), false))
    );
}

#[test]
fn a_returned_handle_is_the_callers_to_wait_for() {
    one("Service.hand", "async", "mailPool", true);
    one("Service.drop", "async", "mailPool", false);
    assert!(starts("Service.waitFor").is_empty(), "{:?}", starts("Service.waitFor"));
}

#[test]
fn handles_made_in_a_function_object_are_waited_for_where_it_is_made() {
    one("Service.fanOutKept", "async", "mailPool", true);
}

#[test]
fn what_cannot_be_shown_to_still_run_is_left_out() {
    let quiet = [
        "audit",
        "fanOut",
        "fanOutByLambda",
        "waitedHere",
        "latched",
        "closed",
        "all",
        "inline",
        "made",
        "keep",
        "onFailure",
    ];
    for method in quiet
        .map(|name| format!("Service.{name}"))
        .iter()
        .chain([&"Mailer.sendFromInside".to_string()])
    {
        assert!(starts(method).is_empty(), "{method}: {:?}", starts(method));
    }
}

#[test]
fn the_rows_appear_only_when_asked_for() {
    assert!(run("effects-starts-off", &[]).is_empty());
}

fn vias(method: &str) -> Vec<String> {
    let mut found: Vec<String> = starts(method).into_iter().map(|(via, ..)| via).collect();
    found.sort();
    found.dedup();
    found
}

#[test]
fn a_function_object_no_known_runner_takes_and_a_call_past_the_proxy_start_nothing() {
    let quiet = [
        "returned",
        "mapped",
        "unused",
        "local",
        "anonymous",
        "plainObject",
        "sameThread",
    ];
    for method in quiet.map(|name| format!("Shapes.{name}")) {
        assert!(starts(&method).is_empty(), "{method}: {:?}", starts(&method));
    }
    assert_eq!(vias("Shapes.alias"), ["executor"]);
    assert_eq!(vias("Shapes.injected"), ["async"]);
}

#[test]
fn work_waited_for_through_helpers_and_handles_is_marked_and_left_out() {
    for method in ["helperLatched", "awaited", "passedOn", "manyJoined", "composedJoined"] {
        let found: Vec<_> = starts(&format!("Shapes.{method}"));
        assert!(found.is_empty(), "{method}: {found:?}");
    }
    let all = run("effects-starts-all", &["--debug", "effects-starts=all"]);
    for method in ["helperLatched", "awaited", "passedOn", "manyJoined", "composedJoined"] {
        let name = format!("Shapes.{method}");
        assert!(
            all.iter()
                .any(|row| row["method"] == name.as_str() && row["waited"] == true),
            "{method}"
        );
    }
}

#[test]
fn references_interfaces_and_named_tasks_are_starts() {
    assert_eq!(vias("Shapes.allButNotWaited"), ["async"]);
    assert_eq!(vias("Shapes.references"), ["async"]);
    assert_eq!(vias("Shapes.poolReference"), ["executor"]);
    assert_eq!(vias("Shapes.springSubmit"), ["executor"]);
    assert_eq!(vias("Shapes.interfaceAnnotated"), ["async"]);
    assert_eq!(vias("Shapes.everyImplementation"), ["executor"]);
    let task = rows()
        .iter()
        .find(|row| row["method"] == "Shapes.namedTask")
        .expect("row")["task"]
        .clone();
    assert_eq!(task, "p/Job.run()V");
}
