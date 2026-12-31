#![allow(dead_code)]

use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

const NEXT: &str = r#"{ "dependencies": { "next": "16.0.0", "react": "19.0.0" }, "scripts": { "dev": "next dev" } }"#;
const SCRIPTS: [&str; 8] = ["ts", "tsx", "mts", "cts", "js", "jsx", "mjs", "cjs"];
/// Folders that the list of files leaves out, as a run does with build output. Next.js serves routes in them.
const UNLISTED: [&str; 3] = ["build", "dist", "out"];
const MARK: &str = "//~ ";
static RUNS: AtomicUsize = AtomicUsize::new(0);

/// The files of a case, and each `file:line METHOD /address` that it marks as reported.
#[derive(Default)]
struct Case {
    files: Vec<(String, String)>,
    expected: Vec<String>,
}

impl Case {
    fn add(&mut self, line: &str) {
        if let Some(file) = line.strip_prefix("--- ") {
            return self.files.push((file.to_string(), String::new()));
        }
        let (file, text) = self.files.last_mut().expect("a case starts with a file");
        let (code, marked) = line
            .split_once(MARK)
            .map_or((line, None), |(code, marked)| (code, Some(marked)));
        text.push_str(code.trim_end());
        text.push('\n');
        let number = text.lines().count();
        self.expected
            .extend(marked.map(|subject| format!("{file}:{number} {}", subject.trim())));
    }
}

/// The case named `wanted` of a case file: `=== <name>` starts a case and `--- <path>` a file of it. `//~ SUBJECT` at
/// the end of a line says that a request starts there that is reported as `SUBJECT`: the method and the address when a
/// route refuses the method, the address alone when no route serves it, `*` for each value in it. The engine never sees
/// the mark. Without a `package.json` of its own, a case is a Next.js app.
fn read(cases: &str, wanted: &str) -> Case {
    let mut case = Case::default();
    let of_case = cases
        .lines()
        .skip_while(|line| line.strip_prefix("=== ") != Some(wanted))
        .skip(1);
    of_case
        .take_while(|line| !line.starts_with("=== "))
        .for_each(|line| case.add(line));
    assert!(!case.files.is_empty(), "no case `{wanted}`");
    if case.files.iter().all(|(file, _)| file != "package.json") {
        case.files.push(("package.json".to_string(), NEXT.to_string()));
    }
    case
}

fn is_script(file: &str) -> bool {
    Path::new(file)
        .extension()
        .and_then(|ending| ending.to_str())
        .is_some_and(|ending| SCRIPTS.contains(&ending))
}

fn answered(files: &[(String, String)]) -> Value {
    answered_in(files, "")
}

/// The report of a run whose `--project` is this folder of the files.
pub fn answered_in(files: &[(String, String)], project: &str) -> Value {
    let run = RUNS.fetch_add(1, Ordering::Relaxed);
    let root: PathBuf = std::env::temp_dir().join(format!("np-request-route-{}-{run}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for (file, text) in files {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("folder");
        std::fs::write(path, text).expect("fixture");
    }
    let is_listed = |file: &&str| is_script(file) && !file.split('/').any(|folder| UNLISTED.contains(&folder));
    let folder = if project.is_empty() {
        String::new()
    } else {
        format!("{project}/")
    };
    let listed: Vec<&str> = files
        .iter()
        .filter_map(|(file, _)| file.strip_prefix(&folder))
        .filter(is_listed)
        .collect();
    std::fs::write(root.join("files.txt"), listed.join("\n")).expect("list");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["request-without-route", "--project"])
        .arg(root.join(project))
        .arg("--files")
        .arg(root.join("files.txt"))
        .arg("--out")
        .arg(root.join("out.json"))
        .status()
        .expect("engine runs");
    assert!(status.success());
    let output = std::fs::read_to_string(root.join("out.json")).expect("output");
    let _ = std::fs::remove_dir_all(&root);
    serde_json::from_str(&output).expect("json")
}

/// The findings of a case.
pub fn findings(cases: &str, name: &str) -> Vec<Value> {
    let output = answered(&read(cases, name).files);
    assert_eq!(output["handBacks"], serde_json::json!([]), "{name}");
    output["findings"].as_array().expect("findings").clone()
}

/// Reports exactly the marked lines, each once.
pub fn assert_case(cases: &str, name: &str) {
    let mut expected = read(cases, name).expected;
    let place = |found: &Value| {
        let subject = found["data"]["subject"].as_str().expect("subject");
        format!("{}:{} {subject}", found["file"].as_str().expect("file"), found["line"])
    };
    let mut found: Vec<String> = findings(cases, name).iter().map(place).collect();
    expected.sort();
    found.sort();
    assert_eq!(found, expected, "{name}: found, then expected");
}

/// Every case of a file has a test, and only a file of silent cases has cases without a mark.
pub fn assert_all_tested(cases: &str, tested: &[&str], is_silent: bool) {
    let mut named: Vec<&str> = cases.lines().filter_map(|line| line.strip_prefix("=== ")).collect();
    for name in &named {
        assert_eq!(read(cases, name).expected.is_empty(), is_silent, "{name}");
    }
    let mut tested = tested.to_vec();
    named.sort_unstable();
    tested.sort_unstable();
    assert_eq!(named, tested);
}
