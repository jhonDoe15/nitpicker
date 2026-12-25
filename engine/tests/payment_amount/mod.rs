pub mod stress;

use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

const COMMAND: &str = "payment-amount-from-request";
const OPEN: char = '«';
const CLOSE: char = '»';

/// One small project. `« »` around an expression of its text says that the rule reports it.
#[derive(Default)]
struct Case {
    name: String,
    files: Vec<(String, String)>,
}

#[derive(Debug, PartialEq, PartialOrd, Eq, Ord)]
pub struct Place {
    file: String,
    line: usize,
    column: usize,
    marked: String,
}

fn cases(text: &str) -> Vec<Case> {
    let mut cases: Vec<Case> = Vec::new();
    for line in text.lines() {
        if let Some(name) = line.strip_prefix("=== ") {
            cases.push(Case {
                name: name.to_string(),
                files: Vec::new(),
            });
            continue;
        }
        let case = cases.last_mut().expect("a case starts with ===");
        if let Some(file) = line.strip_prefix("--- ") {
            case.files.push((file.to_string(), String::new()));
            continue;
        }
        let (_, text) = case.files.last_mut().expect("a file starts with ---");
        text.push_str(line);
        text.push('\n');
    }
    cases
}

/// The text without its marks, and what they mark.
fn unmarked(file: &str, text: &str) -> (String, Vec<Place>) {
    let (mut plain, mut places) = (String::new(), Vec::new());
    for (index, line) in text.lines().enumerate() {
        let mut parts = line.split(OPEN);
        let mut kept = parts.next().unwrap_or_default().to_string();
        for part in parts {
            let (marked, after) = part.split_once(CLOSE).expect("a mark ends on its line");
            let column = kept.encode_utf16().count() + 1;
            places.push(Place {
                file: file.to_string(),
                line: index + 1,
                column,
                marked: marked.to_string(),
            });
            kept.push_str(marked);
            kept.push_str(after);
        }
        plain.push_str(&kept);
        plain.push('\n');
    }
    (plain, places)
}

fn write(root: &Path, file: &str, text: &str) {
    let path = root.join(file);
    std::fs::create_dir_all(path.parent().expect("parent")).expect("folder");
    std::fs::write(path, text).expect("fixture");
}

/// The rule reads words in the paths inside a project, so the folder around it holds words that must not count.
fn answered(group: &str, index: usize, files: &[(String, String)]) -> Value {
    let root: PathBuf = std::env::temp_dir().join(format!("np-{}-{group}-{index}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let project = root.join("admin-donations").join("app");
    for (file, text) in files {
        write(&project, file, text);
    }
    let names: Vec<&str> = files.iter().map(|(file, _)| file.as_str()).collect();
    write(&root, "files.txt", &names.join("\n"));
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args([COMMAND, "--project"])
        .arg(&project)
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

/// What the message calls the value: its first name in backticks.
fn named(message: &str) -> &str {
    message.split('`').nth(1).unwrap_or_default()
}

fn is_part_of_name(character: char) -> bool {
    character.is_alphanumeric() || matches!(character, '_' | '$' | '.')
}

/// The message names a whole value inside the marked expression, or a property of the marked object.
fn fits(message: &str, marked: &str) -> bool {
    let name = named(message);
    let is_whole = |(at, _): (usize, &str)| {
        !marked[..at].ends_with(is_part_of_name) && !marked[at + name.len()..].starts_with(is_part_of_name)
    };
    !name.is_empty() && (marked.match_indices(name).any(is_whole) || name.starts_with(&format!("{marked}.")))
}

fn found(output: &Value) -> Vec<(String, usize, usize, String)> {
    let number = |value: &Value| value.as_u64().expect("number") as usize;
    let text = |value: &Value| value.as_str().expect("text").to_string();
    let rows = output["findings"].as_array().expect("findings").iter();
    let mut found: Vec<_> = rows
        .map(|row| {
            (
                text(&row["file"]),
                number(&row["line"]),
                number(&row["column"]),
                text(&row["message"]),
            )
        })
        .collect();
    found.sort();
    found
}

/// The problem with a case, if the engine does not answer it as marked.
fn problem(group: &str, index: usize, case: &Case) -> Option<String> {
    let (mut files, mut expected) = (Vec::new(), Vec::new());
    for (file, text) in &case.files {
        let (plain, places) = unmarked(file, text);
        files.push((file.clone(), plain));
        expected.extend(places);
    }
    expected.sort();
    let output = answered(group, index, &files);
    if output["handBacks"] != serde_json::json!([]) {
        return Some(format!("{}: not read: {}", case.name, output["handBacks"]));
    }
    let found = found(&output);
    let is_same = found.len() == expected.len()
        && found
            .iter()
            .zip(&expected)
            .all(|((file, line, column, message), place)| {
                (file, line, column) == (&place.file, &place.line, &place.column) && fits(message, &place.marked)
            });
    (!is_same).then(|| format!("{}\n    expected {expected:?}\n    found    {found:?}", case.name))
}

/// Runs every case of a file and names all that are answered wrongly.
pub fn assert_cases(group: &str, text: &str) {
    let cases = cases(text);
    assert!(!cases.is_empty());
    let problems: Vec<String> = cases
        .iter()
        .enumerate()
        .filter_map(|(index, case)| problem(group, index, case))
        .collect();
    assert!(
        problems.is_empty(),
        "{} of {} cases:\n{}",
        problems.len(),
        cases.len(),
        problems.join("\n")
    );
}

/// The messages for one file.
pub fn messages(group: &str, text: &str) -> Vec<String> {
    let files = [("server/checkout.ts".to_string(), text.to_string())];
    found(&answered(group, 0, &files))
        .into_iter()
        .map(|(_, _, _, message)| message)
        .collect()
}
