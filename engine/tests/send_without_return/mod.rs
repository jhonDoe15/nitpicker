//! Handlers written as text: `=== <name>` starts a case, and `//~ <kind> <text>` at the end of a line says that the
//! hand-off that starts on this line is reported, with the message that `messages.tsv` gives for the kind. The rule
//! never sees the mark.
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

const MARK: &str = "//~ ";
const MESSAGES: &str = include_str!("messages.tsv");
static RUNS: AtomicUsize = AtomicUsize::new(0);

/// A finding: its line and column, its end line and column, and its message.
pub type Finding = (u64, u64, u64, u64, String);

fn message(kind: &str, text: &str) -> String {
    let template = MESSAGES
        .lines()
        .find_map(|line| line.strip_prefix(kind)?.strip_prefix('\t'));
    template
        .unwrap_or_else(|| panic!("no message `{kind}`"))
        .replace("{text}", text)
}

/// The code of a case, and the line and message of each finding it expects.
fn read(cases: &str, wanted: &str) -> (String, Vec<(u64, String)>) {
    let (mut code, mut expected) = (String::new(), Vec::new());
    let of_case = cases
        .lines()
        .skip_while(|line| line.strip_prefix("=== ") != Some(wanted))
        .skip(1);
    for (line, number) in of_case.take_while(|line| !line.starts_with("=== ")).zip(1..) {
        let (text, mark) = line
            .split_once(MARK)
            .map_or((line, None), |(text, mark)| (text.trim_end(), Some(mark)));
        code.push_str(text);
        code.push('\n');
        if let Some((kind, text)) = mark.map(|mark| mark.split_once(' ').expect("kind and text")) {
            expected.push((number, message(kind, text)));
        }
    }
    assert!(!code.is_empty(), "no case `{wanted}`");
    (code, expected)
}

/// What the rule reports for the code of one file, in order.
pub fn findings(code: &str) -> Vec<Finding> {
    let run = RUNS.fetch_add(1, Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!("np-send-without-return-{}-{run}", std::process::id()));
    std::fs::create_dir_all(&root).expect("folder");
    let (file, list) = (root.join("handler.ts"), root.join("files.tsv"));
    std::fs::write(&file, code).expect("code");
    std::fs::write(&list, format!("{}\thandler.ts", file.display())).expect("list");
    let output = Command::new(Path::new(env!("CARGO_BIN_EXE_nitpicker-engine")))
        .args(["typescript-lint", "--rules", "no-send-without-return", "--files"])
        .arg(&list)
        .output()
        .expect("engine runs");
    let _ = std::fs::remove_dir_all(&root);
    assert!(output.status.success());
    let rows = crate::lint_rows::rows(&output.stdout);
    let number = |row: &[serde_json::Value], cell: usize| row[cell].as_u64().expect("number");
    let mut found: Vec<Finding> = rows
        .iter()
        .map(|row| {
            let message = row[4].as_str().expect("message").to_string();
            (number(row, 2), number(row, 3), number(row, 5), number(row, 6), message)
        })
        .collect();
    found.sort();
    found
}

/// Compares the lines and messages of the findings of a case with its marks.
pub fn holds(cases: &str, name: &str) {
    let (code, expected) = read(cases, name);
    let found = findings(&code)
        .into_iter()
        .map(|(line, _, _, _, message)| (line, message));
    let found: Vec<(u64, String)> = found.collect();
    assert_eq!(found, expected, "found on the left, wanted on the right");
}

/// Every case of a file has a test.
pub fn all_run(cases: &str, tests: &[&str]) {
    let mut names: Vec<&str> = cases.lines().filter_map(|line| line.strip_prefix("=== ")).collect();
    let mut tests = tests.to_vec();
    names.sort_unstable();
    tests.sort_unstable();
    assert_eq!(names, tests);
}

/// A module of tests, one for each named case of a case file.
#[macro_export]
macro_rules! handler_cases {
    ($file:ident: $($name:ident,)*) => {
        mod $file {
            const CASES: &str = include_str!(concat!("send_without_return/cases/", stringify!($file), ".txt"));
            $(#[test]
            fn $name() {
                $crate::send_without_return::holds(CASES, stringify!($name));
            })*
            #[test]
            fn every_case_has_a_test() {
                $crate::send_without_return::all_run(CASES, &[$(stringify!($name)),*]);
            }
        }
    };
}
