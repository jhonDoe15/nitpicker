#![allow(dead_code, reason = "each test target uses only some of these helpers")]
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

pub fn scratch(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("nitpicker-engine-index-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("scratch");
    folder
}

pub fn compile(root: &Path, set: &str, files: &[(&str, &str)], class_path: &[&str]) {
    let source = root.join(set).join("src");
    let paths: Vec<PathBuf> = files
        .iter()
        .map(|(name, text)| {
            let path = source.join(name);
            std::fs::create_dir_all(path.parent().expect("parent")).expect("folders");
            std::fs::write(&path, text).expect("source");
            path
        })
        .collect();
    let javac = Path::new(&std::env::var("JAVA_HOME").expect("JAVA_HOME"))
        .join("bin")
        .join("javac");
    let entries =
        std::env::join_paths(class_path.iter().map(|other| root.join(other).join("classes"))).expect("class path");
    let mut command = Command::new(javac);
    command
        .arg("-d")
        .arg(root.join(set).join("classes"))
        .arg("-cp")
        .arg(entries)
        .args(paths);
    assert!(
        command
            .env_remove("JAVA_TOOL_OPTIONS")
            .status()
            .expect("javac runs")
            .success()
    );
}

pub fn set(root: &Path, role: &str, name: &str) -> Value {
    json!({ "role": role, "classes": [root.join(name).join("classes")], "sources": [root.join(name).join("src")] })
}

pub struct Built {
    pub report: Value,
    pub answers: String,
}

impl Built {
    pub fn answer(&self, symbol: &str) -> Value {
        let lines = self
            .answers
            .lines()
            .map(|line| serde_json::from_str::<Value>(line).expect("json"));
        lines
            .into_iter()
            .find(|line| line["symbol"] == symbol)
            .unwrap_or_else(|| panic!("no {symbol} in {}", self.answers))
    }
}

pub fn build(root: &Path, name: &str, requests: &[Value], modules: &Value) -> Built {
    let (inbox, report, answers) = (
        root.join(name),
        root.join(format!("{name}.json")),
        root.join(format!("{name}.jsonl")),
    );
    let mut session = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"));
    session
        .arg("--debug")
        .arg(format!("build-index={}", answers.display()))
        .arg("session")
        .arg("--inbox")
        .arg(&inbox);
    let session = session.stderr(Stdio::piped()).spawn().expect("session starts");
    let waited = Instant::now();
    while !inbox.join("session.json").exists() {
        assert!(
            waited.elapsed() < Duration::from_secs(30),
            "the session did not announce itself"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    for (at, request) in requests.iter().enumerate() {
        let part = inbox.join(format!("{at}.part"));
        std::fs::write(&part, request.to_string()).expect("request");
        std::fs::rename(part, inbox.join(format!("{at}.index-module.json"))).expect("rename");
    }
    let plan = json!({ "report": report, "modules": modules });
    std::fs::write(inbox.join("plan.part"), plan.to_string()).expect("plan");
    std::fs::rename(inbox.join("plan.part"), inbox.join("finish")).expect("finish");
    let output = session.wait_with_output().expect("session ends");
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let report = serde_json::from_str(&std::fs::read_to_string(&report).expect("report")).expect("json");
    Built {
        report,
        answers: std::fs::read_to_string(answers).expect("answers"),
    }
}
