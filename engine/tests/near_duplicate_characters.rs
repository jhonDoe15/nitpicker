use serde_json::{Value, json};
use std::process::Command;

const LAST: &str = "\u{10ffff}";

fn searched(name: &str, trees: &[String]) -> Vec<Value> {
    let input = std::env::temp_dir().join(format!("nitpicker-near-{name}-{}.jsonl", std::process::id()));
    let output = input.with_extension("out");
    let header = json!({ "lists": [(0..trees.len()).map(|at| [at]).collect::<Vec<_>>()] }).to_string();
    std::fs::write(&input, format!("{header}\n{}\n", trees.join("\n"))).expect("write");
    let run = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args([
            "near-duplicate-search",
            "--in",
            &input.display().to_string(),
            "--out",
            &output.display().to_string(),
        ])
        .output()
        .expect("engine");
    assert_eq!(run.status.code(), Some(0), "{}", String::from_utf8_lossy(&run.stderr));
    let text = std::fs::read_to_string(&output).expect("output");
    let _ = (std::fs::remove_file(&input), std::fs::remove_file(&output));
    text.lines()
        .map(|line| serde_json::from_str(line).unwrap_or(Value::Null))
        .collect()
}

fn marked(mark: &str) -> String {
    let literal = json!({ "kind": "literal", "literal": "string", "value": mark });
    let call =
        json!({ "kind": "call", "children": [{ "kind": "name", "value": "write", "binding": "free" }, literal] });
    let statement = json!({ "kind": "evaluate", "children": [call] });
    let none = json!({ "kind": "none" });
    let parameters = json!({ "kind": "parameters", "children": [] });
    let body = json!({ "kind": "block", "children": vec![statement; 12] });
    json!({ "kind": "function", "children": [none, parameters, body] }).to_string()
}

#[test]
fn a_reserved_character_keeps_the_copies_of_every_function() {
    let raw = marked(LAST);
    let escaped = raw.replace(LAST, "\\udbff\\udfff");
    let other = marked("plain");
    let lines = searched("last", &[raw, escaped, other.clone(), other]);
    let pairs = lines.last().expect("list")["pairs"].as_array().expect("pairs").clone();
    assert!(
        pairs.contains(&json!([0, 1])) && pairs.contains(&json!([2, 3])),
        "{pairs:?}"
    );
    assert_eq!(lines[0], lines[1]);
    assert!(lines[0]["tree"].to_string().contains(LAST));
}

#[test]
fn a_lone_surrogate_is_not_the_reserved_character() {
    let lone = marked("mark").replace("mark", "\\udbff");
    let last = marked(LAST);
    let both = marked("mark").replace("mark", "\\udbffx\\udfff");
    let lines = searched("lone", &[lone, last, both]);
    assert_eq!(lines[1]["tree"].to_string().matches(LAST).count(), 12);
    assert_ne!(lines[0], lines[1]);
    assert_eq!(lines.len(), 4);
}
