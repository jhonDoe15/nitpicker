//! The starts of message sends and the pool each start runs on, from the `_LeftoverWork` and `_BoundedStart` rows
//! of the same compiled fixture as `effects_starts.rs`: every shape next to one that must give no answer.
use serde_json::Value;
use std::path::Path;
use std::process::Command;
use std::sync::OnceLock;

fn rows() -> &'static [Value] {
    static ROWS: OnceLock<Vec<Value>> = OnceLock::new();
    ROWS.get_or_init(|| {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/effects/classes");
        let work = Path::new(env!("CARGO_TARGET_TMPDIR")).join("effects-starts-pools");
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
            .args(["--debug", "effects-starts"])
            .output()
            .expect("engine runs");
        let report = std::fs::read_to_string(&output)
            .unwrap_or_else(|_| panic!("engine failed: {}", String::from_utf8_lossy(&run.stderr)));
        let report: Value = serde_json::from_str(&report).expect("json");
        report["violations"].as_array().expect("rows").clone()
    })
}

fn of(rule: &str, method: &str) -> Vec<&'static Value> {
    rows()
        .iter()
        .filter(|row| row["rule"] == rule && row["method"] == method)
        .collect()
}

fn text(row: &Value, key: &str) -> String {
    row[key].as_str().unwrap_or("").to_string()
}

#[test]
fn a_send_starts_the_listener_that_reads_its_destination() {
    let expected = [
        ("constant", "orders", "Inbox.order"),
        ("helper", "orders", "Inbox.order"),
        ("record", "orders", "Inbox.order"),
        ("placeholder", "${app.audit}", "Inbox.audit"),
        ("mail", "mailbox", "Inbox.mail"),
        ("queue", "jobs", "Inbox.job"),
        ("defaultExchange", "jobs", "Inbox.job"),
        ("handled", "handled", "Handled.text"),
        ("upload", "uploads", "Inbox.upload"),
    ];
    for (method, destination, listener) in expected {
        let found = of("_LeftoverWork", &format!("Sends.{method}"));
        assert_eq!(found.len(), 1, "{method}: {found:#?}");
        assert_eq!(
            (text(found[0], "via"), text(found[0], "executor")),
            ("message".into(), destination.into())
        );
        let task = text(found[0], "task").replace('/', ".");
        assert!(task.starts_with(&format!("p.{listener}(")), "{method}: {task}");
        let path = found[0]["path"].as_array().expect("path");
        assert_eq!(
            path.last().and_then(Value::as_str),
            Some(format!("{listener}()").as_str()),
            "{method}"
        );
    }
}

#[test]
fn a_send_no_listener_is_shown_to_read_starts_nothing() {
    let quiet = [
        "unread",
        "otherPlaceholder",
        "parameter",
        "eitherTopic",
        "paused",
        "otherBroker",
        "exchange",
        "answered",
    ];
    for method in quiet {
        let found = of("_LeftoverWork", &format!("Sends.{method}"));
        assert!(found.is_empty(), "{method}: {found:?}");
    }
}

#[test]
fn a_start_says_which_pool_runs_it_and_how_many_threads_it_has() {
    let expected = [
        ("four", "field:p/Pooled.four", "4"),
        ("one", "field:p/Pooled.one", "1"),
        ("cached", "field:p/Pooled.cached", "open"),
        ("queued", "field:p/Pooled.queued", "3"),
        ("direct", "field:p/Pooled.direct", "open"),
        ("sized", "field:p/Pooled.sized", ""),
        ("imports", "bean:imports", "4"),
        ("wired", "bean:reports", "2"),
        ("profiled", "bean:profiled", ""),
        ("named", "bean:reports", "2"),
    ];
    for (method, pool, threads) in expected {
        let method = format!("Pooled.{method}");
        let found = of("_LeftoverWork", &method);
        assert_eq!(found.len(), 1, "{method}: {found:#?}");
        assert_eq!(
            (text(found[0], "pool"), text(found[0], "threads")),
            (pool.into(), threads.into()),
            "{method}"
        );
        let bounded = threads.parse::<u32>().is_ok();
        assert_eq!(of("_BoundedStart", &method).len(), usize::from(bounded), "{method}");
    }
}

#[test]
fn work_waited_for_on_a_bounded_pool_is_still_listed_as_bounded() {
    assert!(of("_LeftoverWork", "Pooled.awaited").is_empty());
    let found = of("_BoundedStart", "Pooled.awaited");
    assert_eq!((found.len(), found[0]["waited"].as_bool()), (1, Some(true)));
}

#[test]
fn a_size_the_code_can_change_or_does_not_show_is_not_given() {
    let unsized_ones = [
        ("Tricky.filling", "field:p/Tricky.filling"),
        ("Tricky.capped", "field:p/Tricky.capped"),
        ("Tricky.later", "field:p/Tricky.later"),
        ("Tricky.either", "field:p/Tricky.either"),
        ("Tricky.orGiven", ""),
        ("Tricky.conditionally", ""),
        ("Tricky.replaced", "field:p/Tricky.replaced"),
        ("Tricky.onStage", "common"),
    ];
    for (method, pool) in unsized_ones {
        let found = of("_LeftoverWork", method);
        assert_eq!(found.len(), 1, "{method}: {found:#?}");
        assert_eq!(
            (text(found[0], "pool"), text(found[0], "threads")),
            (pool.into(), String::new()),
            "{method}"
        );
    }
}

#[test]
fn a_field_of_a_parent_class_is_one_pool() {
    for method in ["Tricky.shared", "Tricky.Sub.inherited"] {
        let found = of("_LeftoverWork", method);
        assert_eq!(
            (text(found[0], "pool"), text(found[0], "threads")),
            ("field:p/Tricky.shared".into(), "2".into())
        );
    }
}

#[test]
fn an_unnamed_async_call_has_no_known_pool_when_other_executor_beans_exist() {
    let found = of("_LeftoverWork", "Service.register");
    assert_eq!(
        (text(found[0], "pool"), text(found[0], "threads")),
        ("default".into(), String::new())
    );
}

#[test]
fn a_bean_that_runs_in_the_caller_starts_nothing() {
    for method in ["Pooled.inCaller", "Pooled.synchronous"] {
        assert!(
            of("_LeftoverWork", method).is_empty(),
            "{method}: {:?}",
            of("_LeftoverWork", method)
        );
    }
}
