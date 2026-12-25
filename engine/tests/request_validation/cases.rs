//! Applications written as text: `=== <name>` starts a case, `--- <file>` a file of it, and
//! `!!! <file> @ <code> | <kind> <words>` says what is reported at the only place where the file has that code. The
//! files of `=== common` belong to every case that has no file of the same name.
use super::answered;
use super::messages::message;
use std::collections::BTreeMap;

#[derive(Default)]
struct Case {
    files: BTreeMap<String, String>,
    expected: Vec<(String, String, String)>,
}

fn expected(line: &str) -> (String, String, String) {
    let (at, kind) = line.rsplit_once(" | ").expect("kind");
    let (file, code) = at.split_once(" @ ").expect("place");
    (file.to_string(), code.to_string(), message(kind))
}

fn cases(text: &str) -> BTreeMap<String, Case> {
    let mut cases: BTreeMap<String, Case> = BTreeMap::new();
    let (mut name, mut file) = (String::new(), String::new());
    for line in text.lines() {
        if let Some(title) = line.strip_prefix("=== ") {
            name = title.to_string();
            assert!(
                cases.insert(name.clone(), Case::default()).is_none(),
                "two cases named {name}"
            );
        } else if let Some(path) = line.strip_prefix("--- ") {
            file = path.to_string();
            cases
                .get_mut(&name)
                .expect("case")
                .files
                .insert(file.clone(), String::new());
        } else if let Some(row) = line.strip_prefix("!!! ") {
            cases.get_mut(&name).expect("case").expected.push(expected(row));
        } else {
            let files = &mut cases.get_mut(&name).expect("case").files;
            let content = files.get_mut(&file).expect("file");
            content.push_str(line);
            content.push('\n');
        }
    }
    cases
}

fn place(files: &BTreeMap<String, String>, file: &str, code: &str) -> String {
    let text = files.get(file).unwrap_or_else(|| panic!("no file {file}"));
    assert_eq!(text.matches(code).count(), 1, "`{code}` has to stand once in {file}");
    let at = text.find(code).expect("code");
    let start = text[..at].rfind('\n').map_or(0, |end| end + 1);
    format!("{file}:{}:{}", text[..at].matches('\n').count() + 1, at - start + 1)
}

/// Runs one case of `text` and compares the place and the message of each finding.
pub fn holds(text: &str, name: &str) {
    let mut all = cases(text);
    let mut files = all.remove("common").unwrap_or_default().files;
    let case = all.remove(name).unwrap_or_else(|| panic!("no case {name}"));
    files.extend(case.files);
    let listed: Vec<(&str, &str)> = files
        .iter()
        .map(|(file, text)| (file.as_str(), text.as_str()))
        .collect();
    let output = answered(name, &listed);
    assert_eq!(output["handBacks"], serde_json::json!([]));
    let rows = output["findings"].as_array().expect("findings").iter();
    let mut found: Vec<String> = rows
        .map(|row| {
            let (file, message) = (
                row["file"].as_str().expect("file"),
                row["message"].as_str().expect("message"),
            );
            format!("{file}:{}:{} {message}", row["line"], row["column"])
        })
        .collect();
    let mut wanted: Vec<String> = case
        .expected
        .iter()
        .map(|(file, code, message)| format!("{} {message}", place(&files, file, code)))
        .collect();
    found.sort();
    wanted.sort();
    assert_eq!(found, wanted, "found on the left, wanted on the right");
}

/// Every case of `text` has a test.
pub fn all_run(text: &str, tests: &[&str]) {
    let names: Vec<String> = cases(text).into_keys().filter(|name| name != "common").collect();
    let mut tests: Vec<&str> = tests.to_vec();
    tests.sort_unstable();
    assert_eq!(names, tests);
}

/// A test for each named case of a text file.
#[macro_export]
macro_rules! request_cases {
    ($text:ident: $($name:ident,)*) => {
        $(#[test]
        fn $name() {
            request_validation::cases::holds($text, stringify!($name));
        })*
        #[test]
        fn every_case_has_a_test() {
            request_validation::cases::all_run($text, &[$(stringify!($name)),*]);
        }
    };
}
