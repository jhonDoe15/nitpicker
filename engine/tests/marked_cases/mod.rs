//! Cases of an engine command, written as text. `=== <name>` starts a case, a project of its own, `--- <path>` a file
//! of it, and `« »` marks an expression the command reports.
use serde_json::{Value, json};
use std::path::Path;
use std::process::Command;

const OPEN: char = '«';
const CLOSE: char = '»';

struct Case {
    name: String,
    files: Vec<(String, String)>,
}

#[derive(Debug, PartialEq, PartialOrd, Eq, Ord)]
struct Place {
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

fn answered(command: &str, group: &str, index: usize, files: &[(String, String)]) -> Value {
    let root = std::env::temp_dir().join(format!("np-{command}-{}-{group}-{index}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let project = root.join("app");
    for (file, text) in files {
        write(&project, file, text);
    }
    let names: Vec<&str> = files.iter().map(|(file, _)| file.as_str()).collect();
    write(&root, "files.txt", &names.join("\n"));
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args([command, "--project"])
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

fn rows(output: &Value) -> &Vec<Value> {
    assert_eq!(output["handBacks"], json!([]), "a file was not read");
    output["findings"].as_array().expect("findings")
}

/// A finding is at the marked place, and its message starts with the marked expression in backticks.
fn fits(row: &Value, place: &Place) -> bool {
    row["file"] == json!(place.file)
        && row["line"] == json!(place.line)
        && row["column"] == json!(place.column)
        && row["message"]
            .as_str()
            .is_some_and(|message| message.starts_with(&format!("`{}` ", place.marked)))
}

/// The problem with a case, if the engine does not answer it as marked.
fn problem(command: &str, group: &str, index: usize, case: &Case) -> Option<String> {
    let (mut files, mut expected) = (Vec::new(), Vec::new());
    for (file, text) in &case.files {
        let (plain, places) = unmarked(file, text);
        files.push((file.clone(), plain));
        expected.extend(places);
    }
    let output = answered(command, group, index, &files);
    let found = rows(&output);
    let missed: Vec<&Place> = expected
        .iter()
        .filter(|place| !found.iter().any(|row| fits(row, place)))
        .collect();
    let wrong: Vec<&Value> = found
        .iter()
        .filter(|row| !expected.iter().any(|place| fits(row, place)))
        .collect();
    let is_right = missed.is_empty() && wrong.is_empty() && found.len() == expected.len();
    (!is_right).then(|| format!("{}\n    missed {missed:?}\n    wrong  {wrong:?}", case.name))
}

/// Runs every case of a file and names all that are answered wrongly.
pub fn assert_cases(command: &str, group: &str, text: &str) {
    let cases = cases(text);
    assert!(!cases.is_empty());
    let problems: Vec<String> = cases
        .iter()
        .enumerate()
        .filter_map(|(index, case)| problem(command, group, index, case))
        .collect();
    assert!(
        problems.is_empty(),
        "{} of {} cases:\n{}",
        problems.len(),
        cases.len(),
        problems.join("\n")
    );
}

/// The message of the only finding for one file.
pub fn message(command: &str, group: &str, file: &str, text: &str) -> String {
    let output = answered(command, group, 0, &[(file.to_string(), text.to_string())]);
    let found = rows(&output);
    assert_eq!(found.len(), 1, "{found:?}");
    found[0]["message"].as_str().expect("message").to_string()
}
