//! The leftover-work fact on a fixture crate: a `// start:` comment names the starts of its line, and no other line
//! has one.
use std::path::Path;
use std::process::Command;

/// `file:line via [kept]` for every start of the comments.
fn expected(root: &Path, files: &[&str]) -> Vec<String> {
    let mut found = Vec::new();
    for file in files {
        let text = std::fs::read_to_string(root.join(file)).expect("fixture");
        for (number, line) in text.lines().enumerate() {
            let Some((_, start)) = line.split_once("// start: ") else {
                continue;
            };
            found.push(format!("{file}:{} {start}", number + 1));
        }
    }
    found.sort();
    found
}

#[test]
fn the_command_reports_the_marked_starts_and_no_others() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/rust-starts");
    let files = ["src/shapes.rs", "src/through.rs"];
    let list = std::env::temp_dir().join(format!("nitpicker-engine-rust-starts-{}.tsv", std::process::id()));
    let lines: Vec<String> = files
        .iter()
        .map(|file| format!("{}\t{file}", root.join(file).display()))
        .collect();
    std::fs::write(&list, lines.join("\n")).expect("list");
    let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["rust-starts", "--files"])
        .arg(&list)
        .output()
        .expect("engine runs");
    let _ = std::fs::remove_file(&list);
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).expect("json");
    let mut found: Vec<String> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .map(|finding| {
            let message = finding["message"].as_str().expect("message");
            let via = message.split(['(', ')']).nth(1).unwrap_or(message);
            let kept = if message.contains("keeps a handle") {
                " kept"
            } else {
                ""
            };
            format!(
                "{}:{} {via}{kept}",
                finding["file"].as_str().expect("file"),
                finding["line"]
            )
        })
        .collect();
    found.sort();
    assert_eq!(found, expected(&root, &files), "{report:#}");
}
