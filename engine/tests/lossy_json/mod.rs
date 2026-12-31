#![allow(dead_code)]
use serde_json::Value;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

const EVENT: &str = "export interface Ev { id: string; at: Date }\n";
const KINDS: [&str; 9] = [
    "Date",
    "Map",
    "Set",
    "bigint",
    "URL",
    "RegExp",
    "Uint8Array",
    "Buffer",
    "Decimal",
];
const EXPECTED: &str = "//~ ";
const START: char = '«';
static RUNS: AtomicUsize = AtomicUsize::new(0);

/// The files of a case, and each `file:line:column member:kind ...` that it says is reported.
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
        let (code, members) = line
            .split_once(EXPECTED)
            .map_or((line, None), |(code, members)| (code, Some(members)));
        let start = code.find(START).map(|at| code[..at].encode_utf16().count() + 1);
        assert_eq!(
            start.is_some(),
            members.is_some(),
            "a start and its members stand on one line: {line}"
        );
        text.push_str(code.replace(START, "").trim_end());
        text.push('\n');
        if let (Some(column), Some(members)) = (start, members) {
            let members = sorted(members.split_whitespace().map(str::to_string).collect());
            self.expected
                .push(format!("{file}:{}:{column} {members}", text.lines().count()));
        }
    }
}

fn sorted(mut members: Vec<String>) -> String {
    members.sort();
    members.join(" ")
}

/// The case named `wanted`: `=== <name>` starts a case and `--- <path>` a file of it. `«` is where a finding starts and
/// `//~ <member>:<kind>` at the end of that line what it names; the engine sees neither. Every case has an `ev.ts` with
/// a date in it, beside the files that import it as `./ev`.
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
    case.files.push(("ev.ts".to_string(), EVENT.to_string()));
    case
}

fn is_script(file: &str) -> bool {
    [".ts", ".tsx"].iter().any(|ending| file.ends_with(ending))
}

/// The findings for some files, as the engine writes them.
pub fn findings(files: &[(String, String)]) -> Vec<Value> {
    let run = RUNS.fetch_add(1, Ordering::Relaxed);
    let root: PathBuf = std::env::temp_dir().join(format!("np-lossy-json-cases-{}-{run}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for (file, text) in files {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("folder");
        std::fs::write(path, text).expect("fixture");
    }
    let listed: Vec<&str> = files
        .iter()
        .map(|(file, _)| file.as_str())
        .filter(|file| is_script(file))
        .collect();
    std::fs::write(root.join("files.txt"), listed.join("\n")).expect("list");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["lossy-json-type", "--project"])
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

/// The members a message names, each with what its type says: `at:Date`, or `fullName:method`.
fn members(message: &str) -> String {
    let told = message.split_once(" is declared ").map_or(message, |(_, told)| told);
    let told = told.split(", but this value").next().expect("text");
    let mut kind = "method";
    let mut members = Vec::new();
    for quoted in told.split('`').skip(1).step_by(2) {
        match KINDS.iter().find(|known| **known == quoted) {
            Some(known) => kind = known,
            None => members.push(format!("{quoted}:{kind}")),
        }
    }
    sorted(members)
}

/// Reports exactly the marked places, and names the members that JSON cannot hold.
pub fn assert_case(cases: &str, name: &str) {
    let Case { files, mut expected } = read(cases, name);
    let row = |found: &Value| {
        let (file, message) = (
            found["file"].as_str().expect("file"),
            found["message"].as_str().expect("message"),
        );
        format!("{file}:{}:{} {}", found["line"], found["column"], members(message))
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
