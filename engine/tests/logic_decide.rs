//! `logic-decide` answers the recorded `shared/logic` questions with the verdicts Z3 gave them.
use serde_json::Value;
use std::process::{Command, Output};

fn engine(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_nitpicker-engine")).args(args).current_dir(env!("CARGO_MANIFEST_DIR")).output().expect("engine")
}

#[test]
fn answers_in_input_order_like_the_recorded_z3_verdicts() {
    let recorded = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/solver/java-go-tests.jsonl")).expect("fixture");
    let rows: Vec<Value> = recorded.lines().take(3).map(|line| serde_json::from_str(line).expect("row")).collect();
    // A `boolean` name with no conditions settles nothing: the flag is read, and the answer is "open".
    let unknown = r#"{"conditions":[],"query":{"kind":"name","value":"free:flag","children":[],"boolean":true},"options":{}}"#;
    let lines: Vec<String> = recorded.lines().take(3).map(str::to_string).chain(std::iter::once(unknown.to_string())).collect();
    let stem = std::env::temp_dir().join(format!("nitpicker-logic-decide-{}", std::process::id()));
    let (input, output) = (stem.with_extension("in"), stem.with_extension("out"));
    std::fs::write(&input, lines.join("\n") + "\n").expect("write");
    let run = engine(&["logic-decide", "--in", &input.display().to_string(), "--out", &output.display().to_string()]);
    assert_eq!(run.status.code(), Some(0), "{}", String::from_utf8_lossy(&run.stderr));
    let text = std::fs::read_to_string(&output).expect("output");
    let _ = (std::fs::remove_file(&input), std::fs::remove_file(&output));
    let answers: Vec<String> = text.lines().map(|line| serde_json::from_str::<Value>(line).expect("line")["result"].as_str().unwrap_or_default().to_string()).collect();
    let mut expected: Vec<String> = rows.iter().map(|row| row["z3"].as_str().unwrap_or_default().to_string()).collect();
    expected.push("open".to_string());
    assert_eq!(answers, expected);
}
