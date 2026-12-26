#![allow(dead_code, reason = "each test target uses only some of these helpers")]

#[path = "../project_check/mod.rs"]
mod project_check;

use serde_json::Value;
use std::sync::atomic::{AtomicUsize, Ordering};

const COMMAND: &str = "rescanned-stream-text";
const MARK: &str = " //~ ";
static RUNS: AtomicUsize = AtomicUsize::new(0);

/// The files of a case, and each `file:line kept` that it marks as reported.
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
        let (code, kept) = line
            .split_once(MARK)
            .map_or((line, None), |(code, kept)| (code, Some(kept)));
        text.push_str(code);
        text.push('\n');
        let number = text.lines().count();
        self.expected.extend(kept.map(|kept| format!("{file}:{number} {kept}")));
    }
}

/// The case named `wanted` of a case file: `=== <name>` starts a case and `--- <path>` a file of it. `//~ kept` at the
/// end of a line says that the line is reported for that kept text; the engine never sees the mark.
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
    case
}

/// The findings of a case.
pub fn findings(cases: &str, name: &str) -> Vec<Value> {
    let run = format!("{}-{name}", RUNS.fetch_add(1, Ordering::Relaxed));
    let answer = project_check::answered(COMMAND, &run, &read(cases, name).files);
    answer["findings"].as_array().expect("findings").clone()
}

/// Reports exactly the marked lines, once each. The first name in backticks of a message is the kept text.
pub fn assert_case(cases: &str, name: &str) {
    let mut expected = read(cases, name).expected;
    let place = |found: &Value| {
        let message = found["message"].as_str().expect("message");
        let kept = message.split('`').nth(1).unwrap_or(message);
        format!("{}:{} {kept}", found["file"].as_str().expect("file"), found["line"])
    };
    let mut found: Vec<String> = findings(cases, name).iter().map(place).collect();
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
