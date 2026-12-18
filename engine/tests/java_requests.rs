//! `java-requests` answers several Java calls in one process with the same reports as separate `java` calls, and each
//! request sees the class path in its own order: `fixtures/java-requests` compiles one class `shade.Api` twice, with
//! and without `@RestrictedApi` on its method, and a request finds the copy its class path names first.
use std::path::{Path, PathBuf};
use std::process::Command;

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures")
}

fn scratch(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("nitpicker-engine-requests-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("scratch");
    folder
}

fn java_files(folder: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut pending = vec![folder.to_path_buf()];
    while let Some(folder) = pending.pop() {
        for entry in std::fs::read_dir(folder).expect("folder").flatten() {
            let path = entry.path();
            if path.is_dir() {
                pending.push(path);
            } else if path.extension().is_some_and(|extension| extension == "java") {
                found.push(path);
            }
        }
    }
    found
}

fn javac(out: &Path, sources: &[PathBuf]) {
    let javac = Path::new(&std::env::var("JAVA_HOME").expect("JAVA_HOME")).join("bin").join("javac");
    let status = Command::new(javac).arg("-d").arg(out).args(sources).env_remove("JAVA_TOOL_OPTIONS").status().expect("javac runs");
    assert!(status.success());
}

/// Two class folders that hold `shade.Api`: `marked` with `@RestrictedApi` on `call`, `plain` without.
fn libraries(root: &Path) -> (PathBuf, PathBuf) {
    let base = fixtures().join("java-requests");
    let annotation = fixtures().join("errorprone-restricted").join("library").join("com");
    let (marked, plain) = (root.join("marked"), root.join("plain"));
    javac(&marked, &[java_files(&base.join("marked")), java_files(&annotation)].concat());
    javac(&plain, &java_files(&base.join("plain")));
    (marked, plain)
}

fn path_list(entries: &[&Path]) -> String {
    std::env::join_paths(entries).expect("class path").to_string_lossy().into_owned()
}

fn engine(settings: &[&str], args: &[String]) -> std::process::Output {
    let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine")).args(settings).args(args).output().expect("engine runs");
    assert!(output.status.success(), "{args:?}: {}", String::from_utf8_lossy(&output.stderr));
    output
}

/// Runs each call alone and all of them as requests of one process; returns the reports of both, in order.
fn both(settings: &[&str], calls: &[Vec<String>], root: &Path) -> (Vec<String>, Vec<String>) {
    let read = |path: &Path| std::fs::read_to_string(path).expect("report");
    let mut alone = Vec::new();
    let mut lines = Vec::new();
    for (at, call) in calls.iter().enumerate() {
        let (single, streamed) = (root.join(format!("alone-{at}.json")), root.join(format!("streamed-{at}.json")));
        let with_out = |out: &Path| [call.clone(), vec!["--out".into(), out.display().to_string()]].concat();
        engine(&[&["java"], settings].concat(), &with_out(&single));
        alone.push(read(&single));
        lines.push(serde_json::to_string(&with_out(&streamed)).expect("line"));
    }
    let requests = root.join("requests.jsonl");
    std::fs::write(&requests, lines.join("\n")).expect("requests");
    let output = engine(&[&["java-requests"], settings, &["--requests"]].concat(), &[requests.display().to_string()]);
    let totals = String::from_utf8_lossy(&output.stderr);
    let reused = totals.lines().last().and_then(|line| line.split("reused ").nth(1)?.split(',').next()?.parse::<usize>().ok());
    assert!(calls.len() < 2 || reused.is_some_and(|reused| reused > 0), "{totals}");
    let answers = String::from_utf8_lossy(&output.stdout);
    assert_eq!(answers.lines().count(), calls.len(), "{answers}");
    let streamed = (0..calls.len()).map(|at| read(&root.join(format!("streamed-{at}.json")))).collect();
    (alone, streamed)
}

fn restricted_rows(report: &str) -> Vec<String> {
    let report: serde_json::Value = serde_json::from_str(report).expect("json");
    let findings = report["findings"].as_array().expect("findings").iter();
    findings.filter(|finding| finding["rule"] == "RestrictedApi").map(|finding| finding["message"].as_str().expect("message").to_string()).collect()
}

#[test]
fn each_request_finds_the_class_its_own_class_path_names_first() {
    let root = scratch("order");
    let (marked, plain) = libraries(&root);
    let sources = fixtures().join("java-requests").join("sources").display().to_string();
    let call = |entries: &[&Path]| vec![sources.clone(), "--classpath".into(), path_list(entries)];
    let calls = [call(&[&marked, &plain]), call(&[&plain, &marked]), call(&[&marked, &plain])];
    let (alone, streamed) = both(&["--rules", "_ErrorProne", "--errorprone-only", "RestrictedApi"], &calls, &root);
    let _ = std::fs::remove_dir_all(&root);
    assert_eq!(alone, streamed);
    assert_eq!(restricted_rows(&streamed[0]).len(), 1, "{}", streamed[0]);
    assert!(restricted_rows(&streamed[1]).is_empty(), "{}", streamed[1]);
    assert_eq!(streamed[0], streamed[2]);
}

#[test]
fn requests_report_what_separate_calls_report() {
    let root = scratch("same");
    let (marked, plain) = libraries(&root);
    let restricted = fixtures().join("errorprone-restricted").join("sources").display().to_string();
    let run = fixtures().join("errorprone-engine-run").display().to_string();
    let uses = fixtures().join("java-requests").join("sources").display().to_string();
    let calls = [
        vec![run.clone(), "--source".into(), "8".into()],
        vec![uses, "--classpath".into(), path_list(&[&marked, &plain]), "--spotbugs-classpath".into(), path_list(&[&plain])],
        vec![run, "--release".into(), "17".into()],
        vec![restricted, "--classpath".into(), path_list(&[&marked])],
    ];
    let (alone, streamed) = both(&[], &calls, &root);
    let _ = std::fs::remove_dir_all(&root);
    for (at, (alone, streamed)) in alone.iter().zip(&streamed).enumerate() {
        assert_eq!(alone, streamed, "request {}", at + 1);
    }
}

#[test]
fn each_request_keeps_its_own_rules_and_settings() {
    let root = scratch("settings");
    let (marked, plain) = libraries(&root);
    let uses = fixtures().join("java-requests").join("sources").display().to_string();
    let run = fixtures().join("errorprone-engine-run").display().to_string();
    let classpath = path_list(&[&marked, &plain]);
    let calls = [
        vec![uses.clone(), "--classpath".into(), classpath.clone(), "--rules".into(), "_ErrorProne".into(), "--errorprone-only".into(), "RestrictedApi".into()],
        vec![run.clone(), "--rules".into(), "UnnecessaryStringBuilder".into()],
        vec![uses, "--classpath".into(), classpath, "--rules".into(), "_ErrorProne".into(), "--errorprone-only".into(), "UnusedMethod".into()],
        vec![run],
    ];
    let (alone, streamed) = both(&[], &calls, &root);
    let _ = std::fs::remove_dir_all(&root);
    for (at, (alone, streamed)) in alone.iter().zip(&streamed).enumerate() {
        assert_eq!(alone, streamed, "request {}", at + 1);
    }
    assert_eq!(restricted_rows(&streamed[0]).len(), 1, "{}", streamed[0]);
    assert!(restricted_rows(&streamed[2]).is_empty(), "{}", streamed[2]);
}

#[test]
fn a_request_line_cannot_change_what_holds_for_every_request() {
    let root = scratch("refused");
    let requests = root.join("requests.jsonl");
    std::fs::write(&requests, r#"["src", "--out", "x.json", "--jdk", "/elsewhere"]"#).expect("requests");
    let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine")).args(["java-requests", "--requests"]).arg(&requests).output().expect("engine runs");
    let _ = std::fs::remove_dir_all(&root);
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("line 1: --jdk goes on the command line"));
    let root = scratch("missing");
    let requests = root.join("requests.jsonl");
    std::fs::write(&requests, "[\"no/such/folder\", \"--out\", \"x.json\"]").expect("requests");
    let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine")).args(["java-requests", "--requests"]).arg(&requests).output().expect("engine runs");
    let _ = std::fs::remove_dir_all(&root);
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("line 1: no/such/folder does not exist"));
}
