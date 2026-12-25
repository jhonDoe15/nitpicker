use serde_json::Value;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

static RUNS: AtomicUsize = AtomicUsize::new(0);

const MANIFEST: &str = "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2021\"\n";

pub fn facts_with(files: &[(&str, &str)], options: &[(&str, &str)]) -> Value {
    let run = RUNS.fetch_add(1, Ordering::Relaxed);
    let work = std::env::temp_dir().join(format!("nitpicker-engine-call-sites-rust-{}-{run}", std::process::id()));
    let project = work.join("project");
    for (file, text) in files.iter().chain(&[("Cargo.toml", MANIFEST)]) {
        let path = project.join(file);
        std::fs::create_dir_all(path.parent().expect("folder")).expect("folder");
        std::fs::write(path, text).expect("source");
    }
    let names: Vec<&str> = files
        .iter()
        .map(|(file, _)| *file)
        .filter(|file| file.ends_with(".rs"))
        .collect();
    let list = work.join("files.txt");
    std::fs::write(&list, names.join("\n")).expect("file list");
    let out = work.join("calls.json");
    let mut command = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"));
    command.args(["call-sites", "--language", "rust", "--out"]).arg(&out);
    command.arg("--project").arg(&project).arg("--files").arg(&list);
    for (flag, text) in options {
        let file = work.join(flag.trim_start_matches('-'));
        std::fs::write(&file, text).expect("option");
        command.arg(flag).arg(file);
    }
    assert!(command.status().expect("engine runs").success());
    let facts = serde_json::from_str(&std::fs::read_to_string(&out).expect("output")).expect("json");
    std::fs::remove_dir_all(&work).expect("clean up");
    facts
}

pub fn facts(source: &str) -> Value {
    facts_with(&[("src/lib.rs", source)], &[])
}

pub fn function<'v>(facts: &'v Value, name: &str) -> &'v Value {
    let found = facts["functions"]
        .as_array()
        .expect("functions")
        .iter()
        .find(|found| found["name"] == name);
    found.unwrap_or_else(|| panic!("no function {name}: {facts:#}"))
}

pub fn reason(facts: &Value, name: &str) -> String {
    function(facts, name)["incomplete"]
        .as_str()
        .unwrap_or("complete")
        .to_string()
}

pub fn each(facts: &Value, name: &str, key: &str) -> Vec<Value> {
    let calls = function(facts, name)["calls"].as_array().expect("calls");
    calls.iter().map(|call| call[key].clone()).collect()
}
