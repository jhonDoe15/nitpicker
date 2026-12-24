use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::Command;

const RULE: &str = "mixed-condition";
const MARK: &str = "// reported ";

type Found = BTreeMap<String, Vec<(u64, String)>>;

fn message(checks: &str) -> String {
    [
        &format!("This condition joins {checks} checks with both `&&` and `||`,"),
        "so a reader has to work out which belong together.",
        "Give each group a name: a `const` or a small function.",
    ]
    .join(" ")
}

fn cases(text: &str) -> BTreeMap<String, String> {
    text.split("## ")
        .skip(1)
        .map(|case| {
            let (name, body) = case.split_once('\n').expect("a case has a body");
            (name.to_string(), body.to_string())
        })
        .collect()
}

fn marked(cases: &BTreeMap<String, String>) -> Found {
    let lines = |text: &str| {
        (1..)
            .zip(text.lines())
            .filter_map(|(at, line)| {
                line.split_once(MARK)
                    .map(|(_, checks)| (at, message(checks)))
            })
            .collect()
    };
    cases
        .iter()
        .map(|(name, text)| (name.clone(), lines(text)))
        .collect()
}

fn without_marks(text: &str) -> String {
    text.lines()
        .map(|line| line.split(MARK).next().unwrap_or_default().trim_end())
        .collect::<Vec<_>>()
        .join("\n")
        + "\n"
}

fn write_cases(group: &str, cases: &BTreeMap<String, String>) -> PathBuf {
    let root = std::env::temp_dir().join(format!(
        "nitpicker-mixed-condition-{group}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("folder");
    let mut list = String::new();
    for (name, text) in cases {
        std::fs::write(root.join(name), without_marks(text)).expect("case");
        list.push_str(&format!("{}\t{name}\n", root.join(name).display()));
    }
    std::fs::write(root.join("files.tsv"), list).expect("list");
    root
}

fn found(group: &str, cases: &BTreeMap<String, String>) -> Found {
    let root = write_cases(group, cases);
    let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["typescript-lint", "--rules", RULE, "--files"])
        .arg(root.join("files.tsv"))
        .output()
        .expect("run nitpicker-engine");
    let _ = std::fs::remove_dir_all(&root);
    assert!(
        output.status.success(),
        "engine failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).expect("json");
    let mut lines: Found = cases
        .keys()
        .map(|name| (name.clone(), Vec::new()))
        .collect();
    for finding in report["findings"].as_array().expect("findings") {
        let row = (
            finding["line"].as_u64().expect("line"),
            finding["message"].as_str().expect("message").to_string(),
        );
        lines
            .get_mut(finding["file"].as_str().expect("file"))
            .expect("case")
            .push(row);
    }
    lines
}

fn check(group: &str, text: &str) {
    let cases = cases(text);
    let (expected, found) = (marked(&cases), found(group, &cases));
    let wrong: Vec<String> = expected
        .iter()
        .filter(|(name, lines)| found[*name] != **lines)
        .map(|(name, lines)| format!("{name}: expected {lines:?}, found {:?}", found[name]))
        .collect();
    assert!(
        wrong.is_empty(),
        "{} of {} cases are wrong:\n{}",
        wrong.len(),
        expected.len(),
        wrong.join("\n")
    );
}

#[test]
fn a_long_condition_with_both_operators_is_reported() {
    check(
        "reported",
        include_str!("typescript_mixed_condition/reported.txt"),
    );
}

#[test]
fn conditions_that_read_as_a_list_are_left_alone() {
    check(
        "silent",
        include_str!("typescript_mixed_condition/silent.txt"),
    );
}
