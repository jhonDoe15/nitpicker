//! The engine's port of Error Prone's nullness analysis answers what Error Prone 2.50.0's `NullnessAnalysis` answers
//! for every expression of the fixtures (switch lowering, guards, loops on `true`, exception handlers, polymorphic
//! calls, static fields of an enum's type), or leaves the expression to Error Prone. The expected answers were printed
//! by a javac plugin asking `getNullness` for each expression, the same on JDK 21 and 25; `null` is no answer. The
//! engine has no answer for names that are not values (a called method's name, a class name), which no check asks.
use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

#[test]
fn nullness_answers_are_error_prones() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let source = root.join("fixtures").join("errorprone-nullness");
    let dump = std::env::temp_dir().join(format!("nitpicker-engine-nullness-answers-{}.tsv", std::process::id()));
    let out = std::env::temp_dir().join(format!("nitpicker-engine-nullness-answers-{}.json", std::process::id()));
    let _ = std::fs::remove_file(&dump);
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&source)
        .args(["--rules", "_ErrorProne", "--debug"])
        .arg(format!("nullness={}", dump.display()))
        .arg("--out")
        .arg(&out)
        .status()
        .expect("engine runs");
    assert!(status.success());
    let dumped = std::fs::read_to_string(&dump).expect("nullness dump");
    let _ = std::fs::remove_file(&dump);
    let _ = std::fs::remove_file(&out);
    let listed: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(root.join("expected").join("errorprone-nullness-answers.json")).expect("expected"),
    )
    .expect("json");
    let expected: BTreeMap<(String, u64, u64), String> = listed["answers"]
        .as_array()
        .expect("answers")
        .iter()
        .map(|row| {
            (
                (
                    row[0].as_str().expect("file").to_string(),
                    row[1].as_u64().expect("start"),
                    row[2].as_u64().expect("end"),
                ),
                row[3].as_str().expect("answer").to_string(),
            )
        })
        .collect();
    let prefix = format!("{}/", source.display());
    let mut wrong = Vec::new();
    let mut sure = 0;
    for line in dumped.lines() {
        let fields: Vec<&str> = line.split('\t').collect();
        let file = fields[0].strip_prefix(&prefix).unwrap_or(fields[0]).to_string();
        let key = (file, fields[2].parse().expect("start"), fields[3].parse().expect("end"));
        let Some(answer) = expected.get(&key) else { continue };
        let engine = fields[5];
        if engine == "UNSURE" || engine == "null" {
            continue;
        }
        if engine != answer {
            wrong.push(format!(
                "{} {}..{} ({}): Error Prone {answer}, engine {engine}",
                key.0, key.1, key.2, fields[4]
            ));
        } else {
            sure += 1;
        }
    }
    assert!(
        wrong.is_empty(),
        "answers that differ from Error Prone's:\n{}",
        wrong.join("\n")
    );
    assert_eq!(
        sure,
        listed["sure"].as_u64().expect("sure"),
        "expressions the engine answers without handing back"
    );
}
