#![allow(dead_code, reason = "each test target uses only some of these helpers")]

#[path = "../project_check/mod.rs"]
mod project_check;

use serde_json::Value;
use std::sync::atomic::{AtomicUsize, Ordering};

const MARK: &str = "//~ ";
static RUNS: AtomicUsize = AtomicUsize::new(0);

/// The files of a case, and each `file:line key` that it marks as reported.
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
        let (code, key) = line
            .split_once(MARK)
            .map_or((line, None), |(code, key)| (code.trim_end(), Some(key)));
        text.push_str(code);
        text.push('\n');
        let number = text.lines().count();
        self.expected.extend(key.map(|key| format!("{file}:{number} {key}")));
    }
}

/// The case named `wanted` of a case file: `=== <name>` starts a case and `--- <path>` a file of it. `//~ key` at the
/// end of a line says that the value of this key, which starts on the line, is reported; the engine never sees the
/// mark.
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
pub fn findings(command: &str, cases: &str, name: &str) -> Vec<Value> {
    let run = format!("{}-{name}", RUNS.fetch_add(1, Ordering::Relaxed));
    let answer = project_check::answered(command, &run, &read(cases, name).files);
    answer["findings"].as_array().expect("findings").clone()
}

/// The only finding of a case.
pub fn only(command: &str, cases: &str, name: &str) -> Value {
    let mut found = findings(command, cases, name);
    assert_eq!(found.len(), 1, "{found:?}");
    found.remove(0)
}

/// The message holds every part, in this order.
pub fn assert_says(finding: &Value, parts: &[&str]) {
    let message = finding["message"].as_str().expect("message");
    let mut rest = message;
    for part in parts {
        let at = rest
            .find(part)
            .unwrap_or_else(|| panic!("`{part}` is missing, or too early, in: {message}"));
        rest = &rest[at + part.len()..];
    }
}

/// Reports exactly the marked lines, once each. The first name in backticks of a message is the key.
pub fn assert_case(command: &str, cases: &str, name: &str) {
    let mut expected = read(cases, name).expected;
    let place = |found: &Value| {
        let message = found["message"].as_str().expect("message");
        let key = message.split('`').nth(1).unwrap_or(message);
        format!("{}:{} {key}", found["file"].as_str().expect("file"), found["line"])
    };
    let mut found: Vec<String> = findings(command, cases, name).iter().map(place).collect();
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

/// A module of tests, one for each named case of a case file.
#[macro_export]
macro_rules! overwritten_cases {
    ($command:expr, $file:ident, $path:literal, $($name:ident)*) => {
        mod $file {
            const CASES: &str = include_str!(concat!("overwritten/", $path));

            $(#[test]
            fn $name() {
                $crate::overwritten::assert_case($command, CASES, stringify!($name));
            })*

            #[test]
            fn every_case_of_the_file_has_a_test() {
                $crate::overwritten::assert_all_tested(CASES, &[$(stringify!($name)),*]);
            }
        }
    };
}
