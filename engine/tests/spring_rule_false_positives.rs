use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

static RUNS: AtomicUsize = AtomicUsize::new(0);

fn manifest() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn rule(name: &str, properties: &[(&str, &str)]) -> serde_json::Value {
    let ruleset =
        std::fs::read_to_string(manifest().join("../languages/java/gradle/spring-ruleset.xml")).expect("ruleset");
    let found = regex::Regex::new(&format!(
        r#"(?s)<rule name="{name}" [^>]*?message="([^"]*)".*?<value><!\[CDATA\[(.*?)\]\]></value>"#
    ))
    .expect("pattern")
    .captures(&ruleset)
    .unwrap_or_else(|| panic!("no rule {name}"));
    let properties: serde_json::Map<String, serde_json::Value> = properties
        .iter()
        .map(|(key, value)| {
            (
                key.to_string(),
                serde_json::json!({"type": "List[String]", "value": value}),
            )
        })
        .collect();
    serde_json::json!({"name": name, "file": "spring-ruleset.xml", "message": &found[1], "xpath": &found[2], "suppress": "", "properties": properties})
}

fn reported(fixture: &str, name: &str, properties: &[(&str, &str)]) -> Vec<String> {
    let run = RUNS.fetch_add(1, Ordering::Relaxed);
    let dir: PathBuf = std::env::temp_dir().join(format!("nitpicker-spring-fp-{}-{run}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp dir");
    let (out, rules) = (dir.join("out.json"), dir.join("rules.json"));
    std::fs::write(
        &rules,
        serde_json::Value::Array(vec![rule(name, properties)]).to_string(),
    )
    .expect("write rules");
    let sources = manifest().join("tests/fixtures/spring-false-positives").join(fixture);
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
            let file = Path::new(finding["file"].as_str().expect("file"));
            let line = finding["line"].as_u64().expect("line");
            let text = std::fs::read_to_string(sources.join(file.file_name().expect("name"))).expect("source");
            text.lines().nth(line as usize - 1).expect("line").trim().to_string()
        })
        .collect();
    found.sort();
    found
}

fn marked(fixture: &str) -> Vec<String> {
    let mut found: Vec<String> =
        std::fs::read_dir(manifest().join("tests/fixtures/spring-false-positives").join(fixture))
            .expect("fixture")
            .flat_map(|entry| {
                let text = std::fs::read_to_string(entry.expect("entry").path()).expect("source");
                text.lines()
                    .filter(|line| line.contains("// reported"))
                    .map(|line| line.trim().to_string())
                    .collect::<Vec<_>>()
            })
            .collect();
    found.sort();
    assert!(!found.is_empty(), "{fixture} marks nothing that stays reported");
    found
}

fn check(fixture: &str, name: &str, properties: &[(&str, &str)]) {
    assert_eq!(reported(fixture, name, properties), marked(fixture), "{name}");
}

#[test]
fn a_boolean_or_numeric_value_is_no_secret() {
    check("secret-default", "SpringValueSecretDefault", &[]);
}

#[test]
fn a_configuration_without_bean_methods_needs_no_lite_mode() {
    check("lite-configuration", "SpringLiteConfiguration", &[]);
}

#[test]
fn a_self_call_is_matched_to_the_overload_it_runs() {
    check(
        "self-call",
        "SpringProxySelfCall",
        &[("projectProxyAnnotations", ""), ("projectConstraintAnnotations", "")],
    );
}

#[test]
fn a_bearer_token_chain_needs_no_csrf_protection() {
    check("csrf", "SpringCsrfDisabled", &[]);
}

#[test]
fn a_fixed_rate_overlaps_only_where_runs_start_concurrently() {
    check(
        "fixed-rate",
        "SpringScheduledFixedDelay",
        &[("projectConcurrentSchedules", "false")],
    );
    check(
        "fixed-rate-concurrent",
        "SpringScheduledFixedDelay",
        &[("projectConcurrentSchedules", "true")],
    );
}

#[test]
fn the_async_message_says_where_a_void_failure_goes() {
    let message = rule("SpringAsyncExecutor", &[])["message"].to_string();
    assert!(
        message.contains("AsyncUncaughtExceptionHandler, which logs it by default"),
        "{message}"
    );
}

#[test]
fn the_requires_new_message_names_the_write_it_is_right_for() {
    let message = rule("SpringNoRequiresNew", &[])["message"].to_string();
    assert!(message.contains("such as recording a failure status"), "{message}");
}

/// A write in a branch that returns or breaks out of every loop runs once (#5831).
#[test]
fn a_write_in_a_branch_that_leaves_the_loops_runs_once() {
    check("leaving-loops", "SpringDataNoSaveInLoop", &[]);
    check("leaving-helpers", "SpringDataSaveInLoopHelper", &[]);
    check("leaving-updates", "SpringDataRowWriteInLoop", &[]);
    check("leaving-batches", "SpringDataBatchOfOne", &[]);
}

/// A catch is left alone only where the file shows the transaction is not doomed in silence (#5969).
#[test]
fn a_catch_that_cannot_touch_the_transaction_is_not_reported() {
    check("swallowed-transaction", "SpringNoSwallowedTransactionException", &[]);
}
