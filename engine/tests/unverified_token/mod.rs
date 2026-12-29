use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

const COMMAND: &str = "unverified-token-trusted";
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

fn answered(group: &str, index: usize, files: &[(String, String)]) -> Value {
    let root: PathBuf = std::env::temp_dir().join(format!("np-token-{}-{group}-{index}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let project = root.join("app");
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

/// The message starts with the decoder that the marked call uses, or says that the token is parsed by hand.
fn fits(message: &str, marked: &str) -> bool {
    match marked.starts_with("JSON.parse(") {
        true => message.starts_with("The token is parsed by hand"),
        false => message
            .split('`')
            .nth(1)
            .is_some_and(|name| !name.is_empty() && marked.starts_with(name)),
    }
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

/// What the engine reports for a case that is written out in the test, its marks left out.
pub fn findings(group: &str, text: &str) -> Vec<Value> {
    let case = cases(&format!("=== {group}\n{text}")).remove(0);
    let files: Vec<_> = case
        .files
        .iter()
        .map(|(file, text)| (file.clone(), unmarked(file, text).0))
        .collect();
    answered(group, 0, &files)["findings"]
        .as_array()
        .expect("findings")
        .clone()
}
