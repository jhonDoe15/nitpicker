use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

const COMMAND: &str = "stored-secret-in-response";
const OPEN: char = '«';
const CLOSE: char = '»';
const USUAL_COLUMN: &str = "password";
const SHARED: &str = include_str!("shared.txt");

/// One small project. `« »` around an expression of its text says that the rule reports it.
#[derive(Default)]
struct Case {
    name: String,
    files: Vec<(String, String)>,
}

/// Where a finding starts, and the columns that it names.
#[derive(Debug, PartialEq, PartialOrd, Eq, Ord)]
struct Place {
    file: String,
    line: usize,
    column: usize,
    secrets: Vec<String>,
}

/// The text after `--- <name>` in the shared file.
fn shared(name: &str) -> String {
    let file = |line: &&str| line.strip_prefix("--- ") == Some(name);
    let lines: Vec<&str> = SHARED.lines().skip_while(|line| !file(line)).skip(1).collect();
    assert!(!lines.is_empty(), "no shared file {name}");
    lines
        .into_iter()
        .take_while(|line| !line.starts_with("--- "))
        .map(|line| format!("{line}\n"))
        .collect()
}

/// `=== <name>` starts a case, `--- <path>` a file of it, and `--- <path> < <name>` is a file with a shared text.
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
            let given = file.split_once(" < ").map(|(path, name)| (path, shared(name)));
            let (path, text) = given.unwrap_or((file, String::new()));
            case.files.push((path.to_string(), text));
            continue;
        }
        let (_, text) = case.files.last_mut().expect("a file starts with ---");
        text.push_str(line);
        text.push('\n');
    }
    cases
}

/// `« »` marks a row that carries `password`; `«a,b| »` one that carries the columns `a` and `b`.
fn marked(part: &str) -> (Vec<String>, &str) {
    let is_list = |names: &&str| {
        names
            .chars()
            .all(|letter| letter.is_alphanumeric() || matches!(letter, '_' | ','))
    };
    let named = part.split_once('|').filter(|(names, _)| is_list(names));
    let (names, code) = named.unwrap_or((USUAL_COLUMN, part));
    (names.split(',').map(str::to_string).collect(), code)
}

/// The text without its marks, and what they mark.
fn unmarked(file: &str, text: &str) -> (String, Vec<Place>) {
    let (mut plain, mut places) = (String::new(), Vec::new());
    for (index, line) in text.lines().enumerate() {
        let mut parts = line.split(OPEN);
        let mut kept = parts.next().unwrap_or_default().to_string();
        for part in parts {
            let (inside, after) = part.split_once(CLOSE).expect("a mark ends on its line");
            let (secrets, code) = marked(inside);
            let column = kept.encode_utf16().count() + 1;
            places.push(Place {
                file: file.to_string(),
                line: index + 1,
                column,
                secrets,
            });
            kept.push_str(code);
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
    let root: PathBuf = std::env::temp_dir().join(format!("np-secret-{}-{group}-{index}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let project = root.join("internal-tests").join("app");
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

/// The columns that a message names: what stands in backticks before the name of the model.
fn secrets_of(message: &str) -> Vec<String> {
    let columns = message.split_once(" of `").map_or("", |(columns, _)| columns);
    columns.split('`').skip(1).step_by(2).map(str::to_string).collect()
}

fn place_of(row: &Value) -> Place {
    let number = |name: &str| row[name].as_u64().expect("number") as usize;
    let text = |name: &str| row[name].as_str().expect("text").to_string();
    Place {
        file: text("file"),
        line: number("line"),
        column: number("column"),
        secrets: secrets_of(&text("message")),
    }
}

fn rows(output: &Value) -> &Vec<Value> {
    assert_eq!(output["handBacks"], serde_json::json!([]), "a file was not read");
    output["findings"].as_array().expect("findings")
}

fn plain_files(case: &Case) -> (Vec<(String, String)>, Vec<Place>) {
    let (mut files, mut expected) = (Vec::new(), Vec::new());
    for (file, text) in &case.files {
        let (plain, places) = unmarked(file, text);
        files.push((file.clone(), plain));
        expected.extend(places);
    }
    expected.sort();
    (files, expected)
}

/// The problem with a case, if the engine does not answer it as marked.
fn problem(group: &str, index: usize, case: &Case) -> Option<String> {
    let (files, expected) = plain_files(case);
    let mut found: Vec<Place> = rows(&answered(group, index, &files)).iter().map(place_of).collect();
    found.sort();
    (found != expected).then(|| format!("{}\n    expected {expected:?}\n    found    {found:?}", case.name))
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

/// The only finding for some files, written like a case.
pub fn only(group: &str, files: &str) -> Value {
    let cases = cases(&format!("=== only\n{files}"));
    let output = answered(group, 0, &plain_files(&cases[0]).0);
    let found = rows(&output);
    assert_eq!(found.len(), 1, "{found:?}");
    found[0].clone()
}
