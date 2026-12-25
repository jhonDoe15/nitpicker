use serde_json::Value;
use std::path::PathBuf;
use std::process::Command;

/// What the engine answers for a project of these files.
pub fn answered(command: &str, case: &str, files: &[(String, String)]) -> Value {
    let root: PathBuf = std::env::temp_dir().join(format!("np-{command}-{}-{case}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for (file, text) in files {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("folder");
        std::fs::write(path, text).expect("fixture");
    }
    let names: Vec<&str> = files.iter().map(|(file, _)| file.as_str()).collect();
    std::fs::write(root.join("files.txt"), names.join("\n")).expect("list");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args([command, "--project"])
        .arg(&root)
        .arg("--files")
        .arg(root.join("files.txt"))
        .arg("--out")
        .arg(root.join("out.json"))
        .status()
        .expect("engine runs");
    assert!(status.success());
    let output = std::fs::read_to_string(root.join("out.json")).expect("output");
    let _ = std::fs::remove_dir_all(&root);
    let output: Value = serde_json::from_str(&output).expect("json");
    assert_eq!(output["handBacks"], serde_json::json!([]));
    output
}

/// `file:line` and the first names in backticks of each finding, before what to do about it.
pub fn reported(command: &str, case: &str, files: &[(&str, &str)]) -> Vec<String> {
    let files: Vec<(String, String)> = files
        .iter()
        .map(|(file, text)| (file.to_string(), text.to_string()))
        .collect();
    let output = answered(command, case, &files);
    let text = |row: &Value| {
        let message = row["message"].as_str().expect("message");
        let told = message
            .split(", so it goes on")
            .next()
            .and_then(|told| told.split(", but this value").next());
        let names: Vec<&str> = told.expect("text").split('`').skip(1).step_by(2).collect();
        format!(
            "{}:{} {}",
            row["file"].as_str().expect("file"),
            row["line"],
            names.join(" ")
        )
    };
    output["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .map(text)
        .collect()
}

/// Runs the cases of a text file: `=== <name> <lines>` starts a case with the lines it is reported at, and
/// `--- <file>` starts another file of it. `head` is put before the first file of each case.
pub fn assert_cases(command: &str, file: &str, head: &str, cases: &str) {
    let mut files: Vec<(String, String)> = Vec::new();
    let mut expected: Vec<String> = Vec::new();
    let mut case = "";
    for line in cases.lines() {
        if let Some(title) = line.strip_prefix("=== ") {
            let mut words = title.split(' ');
            case = words.next().expect("name");
            expected.extend(words.map(|at| format!("{case}/{file}:{at}")));
            files.push((format!("{case}/{file}"), head.to_string()));
        } else if let Some(other) = line.strip_prefix("--- ") {
            files.push((format!("{case}/{other}"), String::new()));
        } else {
            let (_, text) = files.last_mut().expect("case");
            text.push_str(line);
            text.push('\n');
        }
    }
    let first = files.first().expect("cases").0.replace('/', "-");
    let output = answered(command, &first, &files);
    let findings = output["findings"].as_array().expect("findings");
    let mut found: Vec<String> = findings
        .iter()
        .map(|row| format!("{}:{}", row["file"].as_str().expect("file"), row["line"]))
        .collect();
    found.sort();
    expected.sort();
    assert_eq!(found, expected);
}
