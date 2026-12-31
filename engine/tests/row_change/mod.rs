#![allow(dead_code, reason = "each test target uses only some of these helpers")]
use serde_json::{Value, json};
use std::path::Path;
use std::process::Command;

pub const COMMAND: &str = "row-change-without-effect";
const OPEN: char = '«';
const CLOSE: char = '»';
const SHARED: &str = include_str!("shared.txt");
const VERSIONS: &str = "versions";
/// What a case has installed when it does not say so itself.
const USUAL: &str = "mongoose 8.9.5\nsequelize 6.37.5\n@nestjs/mongoose 11.0.1\n@nestjs/sequelize 11.0.0\n\
                     @typegoose/typegoose 12.10.1\nsequelize-typescript 2.1.6\n";

/// One small project. `« »` around a part of its text says that the rule reports it.
#[derive(Default)]
struct Case {
    name: String,
    files: Vec<(String, String)>,
}

/// The file, line and column where a finding starts.
type Place = (String, usize, usize);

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
/// `--- versions` lists installed packages, one `<name> <version>` a line, in place of the usual ones;
/// `--- apps/a/versions` lists those of a package in the repository.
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

/// The text without its marks, and where they are.
fn unmarked(file: &str, text: &str) -> (String, Vec<Place>) {
    let (mut plain, mut places) = (String::new(), Vec::new());
    for (index, line) in text.lines().enumerate() {
        let mut parts = line.split(OPEN);
        let mut kept = parts.next().unwrap_or_default().to_string();
        for part in parts {
            let (inside, after) = part.split_once(CLOSE).expect("a mark ends on its line");
            places.push((file.to_string(), index + 1, kept.encode_utf16().count() + 1));
            kept.push_str(inside);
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

/// Declares and installs exactly these versions, so that it does not matter where the rule reads them.
fn install(package: &Path, versions: &str) {
    let pairs = versions.lines().filter_map(|line| line.split_once(' '));
    let mut declared = serde_json::Map::new();
    for (name, version) in pairs {
        declared.insert(name.to_string(), json!(version));
        let manifest = json!({ "name": name, "version": version });
        write(
            package,
            &format!("node_modules/{name}/package.json"),
            &manifest.to_string(),
        );
    }
    write(
        package,
        "package.json",
        &json!({ "name": "app", "dependencies": declared }).to_string(),
    );
}

fn answered(group: &str, index: usize, files: &[(String, String)]) -> Value {
    let root = std::env::temp_dir().join(format!("np-row-change-{}-{group}-{index}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let project = root.join("app");
    let (versions, sources): (Vec<_>, Vec<_>) = files.iter().partition(|(file, _)| file.ends_with(VERSIONS));
    if versions.is_empty() {
        install(&project, USUAL);
    }
    for (file, text) in &versions {
        install(&project.join(file).with_file_name(""), text);
    }
    for (file, text) in &sources {
        write(&project, file, text);
    }
    let names: Vec<&str> = sources.iter().map(|(file, _)| file.as_str()).collect();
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

fn place_of(row: &Value) -> Place {
    let number = |name: &str| row[name].as_u64().expect("number") as usize;
    (
        row["file"].as_str().expect("file").to_string(),
        number("line"),
        number("column"),
    )
}

fn rows(output: &Value) -> &Vec<Value> {
    assert_eq!(output["handBacks"], json!([]), "a file was not read");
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
    let missed: Vec<&Place> = expected.iter().filter(|place| !found.contains(place)).collect();
    let wrong: Vec<&Place> = found.iter().filter(|place| !expected.contains(place)).collect();
    (found != expected).then(|| format!("{}\n    missed {missed:?}\n    wrong  {wrong:?}", case.name))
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

/// The findings for some files, written like a case.
pub fn found(group: &str, files: &str) -> Vec<Value> {
    let cases = cases(&format!("=== only\n{files}"));
    rows(&answered(group, 0, &plain_files(&cases[0]).0)).clone()
}
