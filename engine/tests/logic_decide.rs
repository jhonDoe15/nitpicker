//! `logic-decide` answers the recorded `shared/logic` questions with the verdicts Z3 gave them.
use serde_json::Value;
use std::process::{Command, Output};

fn engine(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(args)
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .expect("engine")
}

fn raw_answers_to(name: &str, lines: &[String]) -> String {
    let stem = std::env::temp_dir().join(format!("nitpicker-logic-decide-{name}-{}", std::process::id()));
    let (input, output) = (stem.with_extension("in"), stem.with_extension("out"));
    std::fs::write(&input, lines.join("\n") + "\n").expect("write");
    let run = engine(&[
        "logic-decide",
        "--in",
        &input.display().to_string(),
        "--out",
        &output.display().to_string(),
    ]);
    assert_eq!(run.status.code(), Some(0), "{}", String::from_utf8_lossy(&run.stderr));
    let text = std::fs::read_to_string(&output).expect("output");
    let _ = (std::fs::remove_file(&input), std::fs::remove_file(&output));
    text
}

fn answers_to(name: &str, lines: &[String]) -> Vec<String> {
    let result = |line: &str| {
        serde_json::from_str::<Value>(line).expect("line")["result"]
            .as_str()
            .map(str::to_string)
    };
    raw_answers_to(name, lines)
        .lines()
        .map(|line| result(line).expect("a text result"))
        .collect()
}

#[test]
fn answers_in_input_order_like_the_recorded_z3_verdicts() {
    let recorded = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/solver/java-go-tests.jsonl"
    ))
    .expect("fixture");
    let rows: Vec<Value> = recorded
        .lines()
        .take(3)
        .map(|line| serde_json::from_str(line).expect("row"))
        .collect();
    // A `boolean` name with no conditions settles nothing: the flag is read, and the answer is "open".
    let unknown =
        r#"{"conditions":[],"query":{"kind":"name","value":"free:flag","children":[],"boolean":true},"options":{}}"#;
    let lines: Vec<String> = recorded
        .lines()
        .take(3)
        .map(str::to_string)
        .chain(std::iter::once(unknown.to_string()))
        .collect();
    let answers = answers_to("verdicts", &lines);
    let mut expected: Vec<String> = rows
        .iter()
        .map(|row| row["z3"].as_str().unwrap_or_default().to_string())
        .collect();
    expected.push("open".to_string());
    assert_eq!(answers, expected);
}

#[test]
fn an_example_question_gets_values_a_proof_of_none_or_open() {
    let count = r#"{"kind":"name","value":"count","children":[]}"#;
    let above = |limit: u32| {
        format!(
            r#"{{"kind":"binary","value":">","children":[{count},{{"kind":"literal","value":"{limit}","children":[]}}]}}"#
        )
    };
    let unreadable = r#"{"kind":"binary","value":">","children":[]}"#.to_string();
    let explained = |query: String| {
        let condition = above(10);
        format!(r#"{{"explain":true,"conditions":[{condition}],"query":{query},"options":{{"integers":true}}}}"#)
    };
    let answers = answers_to(
        "examples",
        &[explained(above(11)), explained(above(5)), explained(unreadable)],
    );
    assert_eq!(answers, ["name:\"count\" = 11", "none", "open"]);
}

#[test]
fn a_question_nested_far_deeper_than_others_leaves_every_answer_in_place() {
    let count = r#"{"kind":"name","value":"count","children":[]}"#;
    let compared = |operator: &str, limit: usize| {
        format!(
            r#"{{"kind":"binary","value":"{operator}","children":[{count},{{"kind":"literal","value":"{limit}","children":[]}}]}}"#
        )
    };
    let decided = |query: &str| {
        format!(
            r#"{{"conditions":[{}],"query":{query},"options":{{}}}}"#,
            compared(">", 2000)
        )
    };
    let chain = (1..=90).fold(compared("===", 1000), |left, step| {
        format!(
            r#"{{"kind":"logical","value":"||","children":[{left},{}]}}"#,
            compared("===", 1000 + step)
        )
    });
    let answers = answers_to(
        "deep",
        &[
            decided(&compared(">", 1000)),
            decided(&chain),
            decided(&compared(">", 3000)),
        ],
    );
    assert_eq!(answers, ["true", "false", "open"]);
}

#[test]
fn half_a_surrogate_pair_in_a_text_is_read_and_shown_as_written() {
    let same = |escape: &str| {
        let literal = format!(r#"{{"kind":"literal","value":"\"{escape}\"","children":[]}}"#);
        let name = r#"{"kind":"name","value":"mark","children":[]}"#;
        format!(r#"{{"kind":"binary","value":"===","children":[{name},{literal}]}}"#)
    };
    let asked = |query: &str| {
        format!(
            r#"{{"conditions":[{}],"query":{query},"options":{{}}}}"#,
            same(r"\ud83d")
        )
    };
    assert_eq!(
        answers_to("surrogates", &[asked(&same(r"\ud83d")), asked(&same(r"\ud83e"))]),
        ["true", "false"]
    );

    let shown =
        r#"{"explain":true,"conditions":[],"query":{"kind":"name","value":"\ud83d","children":[]},"options":{}}"#;
    let raw = raw_answers_to("shown-surrogates", &[shown.to_string()]);
    assert_eq!(raw.trim_end(), r#"{"result":"name:\"\ud83d\" = false"}"#);
}

fn joined(operator: &str, operands: &[String]) -> String {
    let nested = |left: &String, right: &String| {
        format!(r#"{{"kind":"logical","value":"{operator}","children":[{left},{right}]}}"#)
    };
    let mut parts = operands.to_vec();
    while parts.len() > 1 {
        parts = parts
            .chunks(2)
            .map(|pair| {
                if let [left, right] = pair {
                    nested(left, right)
                } else {
                    pair[0].clone()
                }
            })
            .collect();
    }
    parts.remove(0)
}

fn same_text(name: &str, text: &str) -> String {
    let name = format!(r#"{{"kind":"name","value":"{name}","children":[]}}"#);
    format!(
        r#"{{"kind":"binary","value":"===","children":[{name},{{"kind":"literal","value":"\"{text}\"","children":[]}}]}}"#
    )
}

#[test]
fn a_question_too_long_to_settle_is_open_and_leaves_the_short_ones_answered() {
    let one_of = |count: usize| {
        joined(
            "||",
            &(0..count)
                .map(|index| same_text("s", &format!("k{index}")))
                .collect::<Vec<String>>(),
        )
    };
    let decided = |query: &str| {
        format!(
            r#"{{"conditions":[{}],"query":{query},"options":{{}}}}"#,
            same_text("s", "other")
        )
    };
    let answers = answers_to(
        "long",
        &[decided(&one_of(1)), decided(&one_of(90)), decided(&one_of(8000))],
    );
    assert_eq!(answers, ["false", "false", "open"]);
}
