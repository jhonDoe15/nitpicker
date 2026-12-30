//! `token-copies` on small projects, and `typescript-renamed`, which writes the blanked files it compares.
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const TOTAL: &str = "const total = price * count + shipping;\n";
const WIDTH: &str = "const width = left * scale + margin;\n";

fn project(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let root = std::env::temp_dir().join(format!("nitpicker-copies-{name}-{}", std::process::id()));
    for (file, text) in files {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("folder");
        std::fs::write(path, text).expect("file");
    }
    root
}

fn engine(root: &Path, arguments: &[&str]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"));
    command.args(arguments).current_dir(root).output().expect("engine")
}

/// The answer to each scan.
fn copies(root: &Path, scans: &[Value]) -> Vec<Value> {
    let lines: Vec<String> = scans.iter().map(ToString::to_string).collect();
    std::fs::write(root.join("scans.jsonl"), lines.join("\n")).expect("scans");
    let run = engine(root, &["token-copies", "--in", "scans.jsonl"]);
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let answers = String::from_utf8(run.stdout).expect("text");
    answers
        .lines()
        .map(|line| serde_json::from_str(line).expect("answer"))
        .collect()
}

/// The two places of each copy.
fn places(found: &Value) -> Vec<String> {
    let place = |side: &Value| format!("{}:{}", side["name"].as_str().expect("name"), side["start"]);
    let rows = found["duplicates"].as_array().expect("duplicates").iter();
    rows.map(|row| format!("{} {}", place(&row["firstFile"]), place(&row["secondFile"])))
        .collect()
}

#[test]
fn a_copy_is_given_with_its_places_and_its_first_text() {
    let copy = format!("{TOTAL}{WIDTH}");
    let files = [
        ("src/a.ts", copy.as_str()),
        ("src/b.ts", &format!("export {{}};\n{copy}")),
        ("src/generated/c.ts", &copy),
        ("src/d.js", &copy),
    ];
    let root = project("exact", &files);
    let settings = json!({ "format": ["typescript"], "minTokens": 10, "minLines": 1, "ignore": ["generated/**"] });
    let mut without = settings.clone();
    without["ignorePattern"] = json!(["const width[^;]*;"]);
    let found = copies(&root, &[settings, without]);
    assert_eq!(places(&found[0]), ["src/a.ts:1 src/b.ts:2"]);
    assert_eq!(found[0]["sources"], 2);
    assert_eq!(found[0]["duplicates"][0]["fragment"], copy.trim_end());
    assert_eq!(found[1]["duplicates"], json!([]));
    std::fs::remove_dir_all(&root).expect("remove");
}

/// Copies that overlap count their lines more than once, so a scan can hold more copied lines than its files have.
#[test]
fn a_scan_with_more_copied_lines_than_lines_is_answered() {
    let texts: Vec<(String, String)> = (0..6).map(|at| (format!("{at}.ts"), TOTAL.repeat(9))).collect();
    let mut files: Vec<(&str, &str)> = texts
        .iter()
        .map(|(file, text)| (file.as_str(), text.as_str()))
        .collect();
    files.push(("other.ts", "class Empty {}\n"));
    let root = project("many", &files);
    let names: Vec<&str> = files.iter().map(|(file, _)| *file).collect();
    let renamed = json!({ "files": names, "minTokens": 9, "minLines": 1 });
    let settings = json!({ "minTokens": 9, "minLines": 1, "threshold": 100, "renamed": renamed });
    let found = copies(&root, &[settings]);
    assert!(places(&found[0]).len() > 1);
    assert!(places(&found[0]["renamed"]).len() > 1);
    std::fs::remove_dir_all(&root).expect("remove");
}

#[test]
fn a_renamed_copy_is_found_without_the_files_that_do_not_parse() {
    let files = [
        ("src/a.ts", TOTAL),
        ("src/b.ts", WIDTH),
        ("src/c.ts", "class Empty {}\n"),
        ("src/broken.ts", "export function open( {\n"),
    ];
    let root = project("renamed", &files);
    let names = files.map(|(file, _)| file);
    let renamed = json!({ "files": names, "minTokens": 8, "minLines": 0 });
    let settings = json!({ "format": ["typescript"], "minTokens": 8, "minLines": 0, "renamed": renamed });
    let found = copies(&root, &[settings]);
    assert_eq!(places(&found[0]), [""; 0]);
    assert_eq!(places(&found[0]["renamed"]), ["src/a.ts:1 src/b.ts:1"]);
    assert_eq!(found[0]["renamed"]["unparsed"][0]["file"], "src/broken.ts");
    std::fs::remove_dir_all(&root).expect("remove");
}

#[test]
fn blanked_files_are_written_except_those_that_do_not_parse() {
    let root = project(
        "blanked",
        &[("a.ts", TOTAL), ("broken.ts", "export function open( {\n")],
    );
    std::fs::write(root.join("files.tsv"), "a.ts\tsrc/a.ts\nbroken.ts\tsrc/broken.ts\n").expect("list");
    let run = engine(&root, &["typescript-renamed", "--files", "files.tsv", "--tree", "tree"]);
    let answer = String::from_utf8_lossy(&run.stdout).into_owned();
    assert!(
        answer.lines().nth(1).expect("hand back").contains("broken.ts"),
        "{answer}"
    );
    let written = std::fs::read_to_string(root.join("tree/src/a.ts")).expect("blanked");
    assert_eq!(written, "const _  = _  * _  + _ ;\n");
    assert!(!root.join("tree/src/broken.ts").exists());
    std::fs::remove_dir_all(&root).expect("remove");
}
