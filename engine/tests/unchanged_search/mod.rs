#![allow(dead_code, reason = "each test target uses only some of these helpers")]
use serde_json::Value;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

const GRAPH: &str = include_str!("graph.ts");
const EXPECTED: &str = "//~ ";
const START: char = '«';
const SCRIPTS: [&str; 3] = [".ts", ".tsx", ".js"];
static RUNS: AtomicUsize = AtomicUsize::new(0);

/// The files of a case, and each `file:line:column function` that it says is reported.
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
        let (code, function) = line
            .split_once(EXPECTED)
            .map_or((line, None), |(code, name)| (code, Some(name)));
        let start = code.find(START).map(|at| code[..at].encode_utf16().count() + 1);
        assert_eq!(
            start.is_some(),
            function.is_some(),
            "a start and its function stand on one line: {line}"
        );
        text.push_str(code.replace(START, "").trim_end());
        text.push('\n');
        if let (Some(column), Some(function)) = (start, function) {
            self.expected
                .push(format!("{file}:{}:{column} {function}", text.lines().count()));
        }
    }
}

/// The case named `wanted`: `=== <name>` starts a case and `--- <path>` a file of it. `«` is where a finding starts
/// and `//~ <function>` at the end of that line the call it names; the engine sees neither. Every case has the
/// `graph.ts` of this folder beside its files.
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
    case.files.push(("graph.ts".to_string(), GRAPH.to_string()));
    case
}

/// The findings for some files, as the engine writes them.
pub fn findings(files: &[(String, String)]) -> Vec<Value> {
    let run = RUNS.fetch_add(1, Ordering::Relaxed);
    let root: PathBuf = std::env::temp_dir().join(format!("np-unchanged-search-{}-{run}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for (file, text) in files {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("folder");
        std::fs::write(path, text).expect("fixture");
    }
    let is_script = |file: &&str| SCRIPTS.iter().any(|ending| file.ends_with(ending));
    let listed: Vec<&str> = files.iter().map(|(file, _)| file.as_str()).filter(is_script).collect();
    std::fs::write(root.join("files.txt"), listed.join("\n")).expect("list");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["unchanged-search-in-loop", "--project"])
        .arg(&root)
        .arg("--files")
        .arg(root.join("files.txt"))
        .arg("--out")
        .arg(root.join("out.json"))
        .status()
        .expect("engine runs");
    assert!(status.success());
    let output = std::fs::read_to_string(root.join("out.json")).expect("output");
    let _ = std::fs::remove_dir_all(&root);
    let output: Value = serde_json::from_str(&output).expect("json");
    assert_eq!(output["handBacks"], serde_json::json!([]));
    output["findings"].as_array().expect("findings").clone()
}

/// The function in the call that a message starts with.
fn called(message: &str) -> &str {
    let call = message.split('`').nth(1).expect("a message names the call");
    call.split('(').next().expect("text")
}

/// Reports exactly the marked places, and names the function called there.
pub fn assert_case(cases: &str, name: &str) {
    let Case { files, mut expected } = read(cases, name);
    let row = |found: &Value| {
        let (file, message) = (
            found["file"].as_str().expect("file"),
            found["message"].as_str().expect("message"),
        );
        format!("{file}:{}:{} {}", found["line"], found["column"], called(message))
    };
    let mut found: Vec<String> = findings(&files).iter().map(row).collect();
    expected.sort();
    found.sort();
    assert_eq!(found, expected, "{name}: found, then expected");
}

/// Every case of a file has a test.
pub fn assert_all_tested(cases: &str, tested: &[&str]) {
    let mut named: Vec<&str> = cases.lines().filter_map(|line| line.strip_prefix("=== ")).collect();
    let mut tested = tested.to_vec();
    named.sort_unstable();
    tested.sort_unstable();
    assert_eq!(named, tested);
}
